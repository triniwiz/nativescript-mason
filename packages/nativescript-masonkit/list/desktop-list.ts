import { ChangedData, EventData, ItemEventData, ProxyViewContainer, StackLayout, View as CoreView } from '@nativescript/core';
import { hasPseudoClasses, setPseudoClass, windowsNativeOf } from '../common';
import { masonDelegate, masonEngine } from '../panel-helpers';
import { createScroller } from '../scroll/scroller';
import { flushStyleSyncs, Style } from '../style';
import { isMasonView_, isText_, native_, style_ } from '../symbols';
import { View } from '../view';
import { ListBase } from './common';
import { RowOffsets } from './row-offsets';

const FIRST_ESTIMATE = 44;
const MIN_OVERSCAN = 200;
// Rows of each template kept for reuse once they have left the screen.
const SPARE_ROWS = 8;
const MAX_CORRECTIONS = 3;

interface Row {
  view: CoreView;
  /** The row's own element, or the block one a plain or inline view is placed in. */
  native: any;
  cell: any;
  template: unknown;
  index: number;
  /** Where the last layout put it; NaN until one has. */
  start: number;
  size: number;
  dirty: boolean;
  reused: boolean;
}

interface Placed {
  native: any;
  row?: Row;
}

interface Target {
  index: number;
  animated: boolean;
  near?: boolean;
}

/**
 * The data-bound list on Windows and Linux. It scrolls once it is given a height, and otherwise is
 * as tall as its rows; either way only the rows in or near view exist, between spacers as tall as
 * the ones that don't.
 */
export abstract class DesktopList extends ListBase {
  get _hasGeneratedContent() {
    return false;
  }

  [style_];
  private _cells = new Map<CoreView, Row>();
  private _rows = new Map<number, Row>();
  private _spare: Row[] = [];
  private _placed: Placed[] = [];
  private _spacers: any[] = [];
  private _offsets = new RowOffsets(FIRST_ESTIMATE);
  private _top = 0;
  private _bottom = 0;
  private _origin = 0;
  /** The row that keeps its place while heights above it change. */
  private _anchor: { row: Row; start: number } | undefined;
  private _target: Target | undefined;
  private _focused: CoreView | undefined;
  private _scrollsItself = false;
  private _dirty = false;
  private _height = 0;
  private _corrections = 0;
  private _arranging = false;
  private _changes: (() => void)[] = [];
  private _endShownAt = -1;
  private _numberedTo = -1;
  private _viewportId = 0;
  private _viewportListener: any;
  private _focusInListener: ((event: any) => void) | undefined;
  private _focusOutListener: (() => void) | undefined;

  constructor() {
    super();
    this[isMasonView_] = true;
  }

  /** `visible` overflow scrolls, as in `<scroll>`. */
  get _visibleOverflowScrolls(): boolean {
    return true;
  }

  get _styleHelper(): Style {
    if (this[style_] === undefined) {
      this[style_] = Style.fromView(this as never, (this as any)._view);
    }
    return this[style_];
  }

  createNativeView() {
    return createScroller((this as any)._view);
  }

  onLoaded(): void {
    this._chooseOverflow();
    super.onLoaded();
  }

  /** Under something that scrolls it is as tall as its rows, like any `ul`; otherwise a flex container can make it shorter and it scrolls. */
  private _chooseOverflow() {
    const style = this._styleHelper;
    if (style.overflowY !== (this._scrollsItself ? 'auto' : 'visible')) return;
    let above = this.parent as any;
    while (above && !scrolls(above)) above = above.parent;
    this._scrollsItself = !above;
    style.overflowY = above ? 'visible' : 'auto';
  }

  initNativeView(): void {
    super.initNativeView();
    const ref = new WeakRef(this);
    this._viewportListener = masonDelegate('NativeScript.Mason.EventListener', (event: any) => ref.deref()?._onViewport(event.Data));
    this._viewportId = masonEngine().AddEventListener(this[native_] as any, 'mason:viewport', this._viewportListener);
    this._focusInListener = (event: any) => (this._focused = this._cellOf(event.target));
    this._focusOutListener = () => (this._focused = undefined);
    this._registerNativeEvent('focusin', this._focusInListener);
    this._registerNativeEvent('focusout', this._focusOutListener);
    this.refresh();
  }

  disposeNativeView(): void {
    if (this._viewportId) masonEngine().RemoveEventListener(this[native_] as any, 'mason:viewport', this._viewportId);
    this._viewportId = 0;
    this._viewportListener = undefined;
    if (this._focusInListener) this._unregisterNativeEvent('focusin', this._focusInListener);
    if (this._focusOutListener) this._unregisterNativeEvent('focusout', this._focusOutListener);
    this._focusInListener = this._focusOutListener = undefined;
    for (const row of [...this._cells.values()]) this._drop(row);
    this._rows.clear();
    this._spare = [];
    this._placed = [];
    this._spacers = [];
    this._anchor = this._focused = undefined;
    super.disposeNativeView();
  }

  get _childrenCount(): number {
    return this._cells.size + this.getChildrenCount();
  }

  public eachChildView(callback: (child: any) => boolean): void {
    super.eachChildView(callback as never);
    for (const view of [...this._cells.keys()]) callback(view);
  }

  public _addViewToNativeVisualTree(child: any, atIndex = -1): boolean {
    // Rows are placed by the list.
    return this._cells.has(child) || super._addViewToNativeVisualTree(child, atIndex);
  }

  public _removeViewFromNativeVisualTree(child: any): void {
    const row = this._cells.get(child);
    if (!row) return super._removeViewFromNativeVisualTree(child);
    masonEngine().RemoveContent(this[native_] as any, row.native);
    this._placed = this._placed.filter((p) => p.row !== row);
    child._isMasonChild = false;
    this._masonForgetNativeChild(child);
  }

  removeChildren() {
    super.removeChildren();
    // Took the rows out of the native list with the rest.
    this._placed = [];
    this._request();
  }

  public refresh(): void {
    this._change(() => {
      this._offsets.resize(this._itemCount());
      for (const row of this._rows.values()) row.dirty = true;
    });
  }

  public _onItemsChanged(args: ChangedData<any>): void {
    const { index, removed, addedCount } = args;
    const gone = removed?.length ?? 0;
    this._change(() => {
      const known = index >= 0 && this._offsets.length - gone + addedCount === this._itemCount();
      if (!known) return this.refresh();
      this._splice(index, gone, addedCount);
    });
  }

  public _scrollToIndex(index: number, animated: boolean): void {
    if (index < 0 || index >= this._itemCount()) return;
    this._target = { index, animated };
    this._request();
  }

  private _itemCount(): number {
    return this.items?.length ?? 0;
  }

  /** Applies a change to the items now, or after the pass that caused it. */
  private _change(apply: () => void) {
    if (this._arranging) {
      this._changes.push(apply);
      return;
    }
    apply();
    this._dirty = true;
    this._request();
  }

  /** Items replaced one for one keep their rows; the ones after them move with theirs. */
  private _splice(at: number, removed: number, added: number) {
    this._offsets.splice(at, removed, added);
    const kept = Math.min(removed, added);
    const rows = [...this._rows.values()];
    this._rows.clear();
    for (const row of rows) {
      if (row.index >= at) {
        row.dirty = true;
        if (row.index >= at + removed) row.index += added - removed;
        else if (row.index >= at + kept) {
          this._retire(row);
          continue;
        }
      }
      this._rows.set(row.index, row);
    }
    // The next row takes the place of a removed one.
    const anchor = this._anchor;
    if (anchor && this._rows.get(anchor.row.index) !== anchor.row) {
      const next = this._rows.get(at + kept);
      this._anchor = next && !isNaN(next.start) ? { row: next, start: anchor.start } : undefined;
    }
  }

  private _request() {
    const native = this[native_] as any;
    if (native && this._viewportId) masonEngine().RequestViewport(native);
  }

  private _cellOf(view: any): CoreView | undefined {
    while (view && view.parent !== this) view = view.parent;
    return view && this._cells.has(view) ? view : undefined;
  }

  private _onViewport(data: string) {
    const values = data.split(' ').map(Number);
    this._top = values[0];
    this._bottom = values[1];
    if (values.length > 4) this._readBoxes(values);
    this._arranging = true;
    try {
      this._arrange();
    } finally {
      this._arranging = false;
    }
    for (const change of this._changes.splice(0)) this._change(change);
    this._notifyEnd();
  }

  /** The last layout's top, height and margins of each native child, the list's own first. */
  private _readBoxes(values: number[]) {
    const placed = this._placed;
    let at = values.length - placed.length * 4;
    if (at < 4) return;
    let previous: Row | undefined;
    for (let i = 0; i < placed.length; i++, at += 4) {
      const row = placed[i].row;
      const start = values[at] - values[at + 2];
      if (i === 0) this._origin = values[at];
      // Up to the next row, since margins between the two can collapse.
      if (previous && (!row || row.index === previous.index + 1)) previous.size = row ? start - previous.start : previous.size;
      if (row) {
        row.start = start;
        row.size = values[at + 1] + values[at + 2] + values[at + 3];
      }
      if (previous) this._offsets.set(previous.index, previous.size);
      previous = row;
    }
    if (previous) this._offsets.set(previous.index, previous.size);
  }

  /** Grids, rows and vertical text don't stack items downwards, so they get all of them. */
  private get _stacks(): boolean {
    const style = this._styleHelper;
    return style.display === 'block' && (style.writingMode ?? 'horizontal-tb') === 'horizontal-tb';
  }

  private _arrange() {
    const offsets = this._offsets;
    const count = offsets.length;
    if (count === 0) {
      if (!this._dirty) return;
      this._anchor = this._target = undefined;
      this._dirty = false;
      this._show([], 0);
      return;
    }
    const extent = Math.min(this._bottom - this._top, 1e5);
    const overscan = Math.max(extent / 2, MIN_OVERSCAN);
    const anchor = this._anchor && this._rows.get(this._anchor.row.index) === this._anchor.row ? this._anchor : undefined;
    // How far the last layout moved what the user was looking at.
    let moved = anchor && !isNaN(anchor.row.start) ? anchor.start - anchor.row.start : 0;
    // A place the layout won't give is let go.
    this._corrections = Math.abs(moved) < 0.5 ? 0 : this._corrections + 1;
    if (this._corrections > MAX_CORRECTIONS) this._corrections = moved = 0;

    let held: Row | undefined;
    if (this._top > this._origin) {
      for (const row of this._rows.values()) {
        const start = row.start + moved;
        if (start + row.size > this._top && start < this._bottom && !(held && held.index < row.index)) held = row;
      }
    }
    // A better estimate moves nothing while no row above is estimated.
    const average = offsets.average;
    if (Math.abs(average - offsets.estimate) > average / 10 && (!held || offsets.measuredTo(held.index))) {
      offsets.estimate = average;
      this._dirty = true;
    }
    let drift = held ? held.start + moved - this._origin - offsets.offset(held.index) : 0;

    const from = this._top - this._origin - drift;
    const to = from + extent;
    const target = this._target;
    const at = target ? offsets.offset(target.index) : 0;
    const wanted = new Set<number>();
    const add = (first: number, last: number) => {
      for (let i = first; i <= last; i++) wanted.add(i);
    };
    if (this._stacks) {
      add(offsets.indexAt(from - overscan), offsets.indexAt(to + overscan));
      if (target) add(offsets.indexAt(at - overscan), offsets.indexAt(at + extent + overscan));
      const focused = this._focused && this._cells.get(this._focused);
      if (focused && this._rows.get(focused.index) === focused) wanted.add(focused.index);
    } else {
      add(0, count - 1);
    }

    if (!this._dirty && Math.abs(moved) < 0.5) {
      const has = (first: number, last: number) => {
        for (let i = first; i <= last; i++) if (!this._rows.has(i)) return false;
        return true;
      };
      const settled = target ? has(offsets.indexAt(at), offsets.indexAt(at + extent)) : has(offsets.indexAt(from - overscan / 2), offsets.indexAt(to + overscan / 2));
      if (settled) return target && this._seek(target, extent);
    }

    const order = [...wanted].sort((a, b) => a - b);
    // The space above can't be negative, nor there at all above the first row: scroll instead.
    const above = offsets.offset(order[0]);
    const scroll = order[0] === 0 ? -drift : Math.max(0, -(above + drift));
    drift += scroll;
    this._dirty = false;
    this._anchor = held && { row: held, start: this._origin + drift + offsets.offset(held.index) };
    this._show(order, above + drift);
    if (held && Math.abs(scroll) >= 0.5) this._scrollBy(scroll);
  }

  private _seek(target: Target, extent: number) {
    const row = this._rows.get(target.index);
    const distance = row.start - this._top;
    if (target.animated && !target.near && Math.abs(distance) > extent * 2) {
      // Close to it first, so the animation runs over rows that exist.
      this._scrollBy(distance - Math.sign(distance) * extent);
      target.near = true;
      return;
    }
    this._target = undefined;
    masonEngine().ScrollIntoView(row.native, 0, 3, target.animated);
    this._request();
  }

  /** Scrolls the list, or the nearest scroller above it that has room to. */
  private _scrollBy(delta: number) {
    for (let view: any = this; view; view = view.parent) {
      if (!scrolls(view)) continue;
      if (!view[isMasonView_]) return view.scrollToVerticalOffset(view.verticalOffset + delta, false);
      if (view.scrollHeight > view.clientHeight) {
        view.scrollTop += delta;
        return;
      }
    }
  }

  /** Makes the rows at `order` the ones that exist, with `above` left for those before them. */
  private _show(order: number[], above: number) {
    const offsets = this._offsets;
    const wanted = new Set(order);
    for (const row of [...this._rows.values()]) {
      if (!wanted.has(row.index)) this._retire(row);
    }
    for (const index of order) {
      const row = this._rows.get(index);
      if (!row || row.dirty) this._bind(index, row);
    }
    if (this._numberedTo !== offsets.length) {
      this._numberedTo = offsets.length;
      for (const row of this._rows.values()) this._number(row);
    }

    const next: Placed[] = [];
    const stacks = this._stacks;
    let spacers = 0;
    const space = (height: number) => stacks && next.push({ native: this._spacer(spacers++, Math.max(0, height)) });
    space(above);
    order.forEach((index, i) => {
      const before = order[i - 1];
      if (i > 0 && index !== before + 1) space(offsets.offset(index) - offsets.offset(before + 1));
      const row = this._rows.get(index);
      next.push({ native: row.native, row });
    });
    space(order.length ? offsets.offset(offsets.length) - offsets.offset(order[order.length - 1] + 1) : 0);
    this._place(next);
    this._trim();
    flushStyleSyncs();
    this._request();
    // A core parent gives it no more height unless asked.
    const height = above + offsets.offset(offsets.length);
    if (height !== this._height) {
      this._height = height;
      this.requestLayout();
    }
  }

  private _place(next: Placed[]) {
    const native = this[native_] as any;
    const engine = masonEngine();
    const keep = new Set(next.map((p) => p.native));
    const current = this._placed.filter((p) => {
      if (keep.has(p.native) && !p.row?.reused) return true;
      engine.RemoveContent(native, p.native);
      return false;
    });
    const base = this._childIndexToNativeChildIndex((this as any)._children.length);
    next.forEach((p, i) => {
      if (p.row) p.row.reused = false;
      if (current[i]?.native === p.native) return;
      const from = current.findIndex((c) => c.native === p.native);
      if (from >= 0) current.splice(from, 1);
      engine.InsertContent(native, p.native, base + i);
      current.splice(i, 0, p);
    });
    this._placed = next;
  }

  private _spacer(index: number, height: number): any {
    let spacer = this._spacers[index];
    if (!spacer) {
      spacer = this._spacers[index] = new View();
      // Keeps the rows' margins from collapsing through it while it's empty.
      spacer._styleHelper.overflowX = spacer._styleHelper.overflowY = 'hidden';
    }
    if (spacer.spacerHeight !== height) {
      spacer.spacerHeight = height;
      spacer._styleHelper.height = height;
    }
    return spacer._view;
  }

  private _templateOf(index: number): unknown {
    const template = this._getItemTemplate(index);
    return template === this._defaultTemplate ? this.itemTemplate : template;
  }

  private _bind(index: number, row: Row | undefined) {
    const template = this._templateOf(index);
    if (row && row.template !== template) {
      this._retire(row);
      row = undefined;
    }
    if (!row) {
      const spare = this._spare.findIndex((r) => r.template === template);
      if (spare >= 0) {
        row = this._spare.splice(spare, 1)[0];
        row.reused = true;
        row.start = NaN;
      }
    }
    const held = row?.view ?? this._getItemTemplate(index).createView();
    const args = <ItemEventData>{ eventName: ListBase.itemLoadingEvent, object: this, index, view: held, android: undefined, ios: undefined };
    this.notify(args);
    const view = args.view || held || this._getDefaultItemContent(index);
    if (!row || view !== row.view) {
      if (row) this._drop(row);
      row = this._adopt(view as CoreView, template);
    }
    row.index = index;
    row.dirty = false;
    this._rows.set(index, row);
    this._prepareItem(row.view, index);
    this._number(row);
  }

  private _number(row: Row) {
    const last = this._offsets.length - 1;
    masonEngine().SetListPosition(row.native, row.index + 1, last + 1);
    if (!hasPseudoClasses(row.view)) return;
    setPseudoClass(row.view, 'first-child', row.index === 0);
    setPseudoClass(row.view, 'last-child', row.index === last);
    setPseudoClass(row.view, 'only-child', last === 0);
  }

  private _adopt(view: CoreView, template: unknown): Row {
    if (view instanceof ProxyViewContainer) {
      const stack = new StackLayout();
      stack.addChild(view);
      view = stack;
    }
    const row: Row = { view, native: undefined, cell: undefined, template, index: -1, start: NaN, size: 0, dirty: false, reused: false };
    this._cells.set(view, row);
    if (view.parent && view.parent !== this) view.parent._removeView(view);
    if (view.parent !== this) this._addView(view);
    const native = windowsNativeOf(view);
    row.native = native;
    if (!isBlock(view)) {
      row.cell = new View();
      row.native = row.cell._view;
      masonEngine().InsertContent(row.native, native, 0);
    }
    (view as any)._isMasonChild = true;
    this._masonAdoptForeign(view);
    return row;
  }

  /** Off screen, kept for another item. */
  private _retire(row: Row) {
    if (this._rows.get(row.index) === row) this._rows.delete(row.index);
    this._spare.push(row);
  }

  private _trim() {
    const templates = new Set<unknown>([this.itemTemplate, ...this._itemTemplatesInternal]);
    const kept = new Map<unknown, number>();
    this._spare = this._spare.filter((row) => {
      const count = (kept.get(row.template) ?? 0) + 1;
      kept.set(row.template, count);
      if (count <= SPARE_ROWS && templates.has(row.template)) return true;
      this._drop(row);
      return false;
    });
  }

  private _drop(row: Row) {
    const view = row.view;
    if (!this._cells.has(view)) return;
    if (view.parent === this) this._removeView(view);
    this._cells.delete(view);
    if (this._focused === view) this._focused = undefined;
    this.notify(<EventData & { view: CoreView }>{ eventName: ListBase.itemDisposedEvent, object: this, view });
  }

  private _notifyEnd() {
    const count = this._offsets.length;
    if (!count || !this._rows.has(count - 1)) {
      this._endShownAt = -1;
      return;
    }
    if (this._endShownAt === count) return;
    this._endShownAt = count;
    this.notify({ eventName: ListBase.loadMoreItemsEvent, object: this });
  }
}

function scrolls(view: any): boolean {
  if (!view[isMasonView_]) return typeof view.scrollToVerticalOffset === 'function';
  return !!view._visibleOverflowScrolls || ['auto', 'scroll'].includes(view._styleHelper?.overflowY);
}

/** Whether a row's element is laid out as a block on its own. */
function isBlock(view: any): boolean {
  if (!view[isMasonView_]) return false;
  const native = view._view;
  return view[isText_] ? !!native.IsListItem : !!native.Children && !view._styleHelper.display.startsWith('inline');
}
