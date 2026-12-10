import { CSSType, EventData, ItemEventData, View } from '@nativescript/core';
import { ListBase, scrollRowIntoView } from './common';
import { Style } from '../style';
import { Tree } from '../tree';
import { isMasonView_, native_, style_ } from '../symbols';
import { appendNativeChild } from '../panel-helpers';
import type * as Native from '../native.linux';

class ListView extends ListBase {
  [style_];
  protected _ordered = false;
  private _itemViews: View[] = [];

  constructor() {
    super();
    this[isMasonView_] = true;
  }

  get _view(): Native.List {
    if (!this[native_]) {
      this[native_] = Tree.instance.createList(this._ordered) as never;
    }
    return this[native_] as never as Native.List;
  }

  // @ts-ignore
  get linux() {
    return this._view;
  }

  get _styleHelper(): Style {
    if (this[style_] === undefined) {
      this[style_] = Style.fromView(this as never, this._view);
    }
    return this[style_];
  }

  createNativeView() {
    return this._view;
  }

  public refresh(): void {
    for (const view of this._itemViews) {
      if (!view) continue;
      this.removeChild(view);
      this.notify(<EventData & { view: View }>{ eventName: ListBase.itemDisposedEvent, object: this, view });
    }
    this._itemViews = [];
    const items: any = this.items;
    const count = items ? (typeof items.length === 'number' ? items.length : 0) : 0;
    for (let index = 0; index < count; index++) {
      const args = <ItemEventData>{ eventName: ListBase.itemLoadingEvent, object: this, index, view: this._getItemTemplate(index).createView() as View, android: undefined, ios: undefined };
      this.notify(args);
      const view = args.view ?? this._getDefaultItemContent(index);
      if (!view) {
        // Keep indices aligned.
        this._itemViews.push(undefined);
        continue;
      }
      this._prepareItem(view, index);
      this.addChild(view);
      this._itemViews.push(view);
    }
  }

  public _scrollToIndex(index: number, animated: boolean): void {
    scrollRowIntoView(this._itemViews, index, animated);
  }

  public _onItemsChanged(): void {
    this.refresh();
  }

  // @ts-ignore
  public _addViewToNativeVisualTree(child: any, atIndex = -1): boolean {
    if (this._windowsAttach(child)) return true;
    const index = this._windowsNativeIndexOf(child, atIndex);
    super._addViewToNativeVisualTree(child, index);
    if (!appendNativeChild(this._view, child, index)) return false;
    this._masonAdoptForeign(child);
    return true;
  }

  // @ts-ignore
  public _removeViewFromNativeVisualTree(child: any): void {
    this._windowsDetachChild(child);
    child._isMasonChild = false;
    // @ts-ignore
    super._removeViewFromNativeVisualTree(child);
  }
}

@CSSType('ul')
export class UnorderedList extends ListView {
  constructor() {
    super();
    this._ordered = false;
  }
}

@CSSType('ol')
export class OrderedList extends ListView {
  constructor() {
    super();
    this._ordered = true;
  }
}
