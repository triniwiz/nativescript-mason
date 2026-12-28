import { beforeEach, describe, expect, it, vi } from 'vitest';

const VIEW = 300;

/** Stacks each list's content and reports it as the native side does. */
const engine = vi.hoisted(() => ({
  nextId: 1,
  listeners: [] as { el: any; type: string; id: number; fn: (event: any) => void }[],
  content: new Map<any, any[]>(),
  requested: new Set<any>(),
  scrolls: [] as any[],
  top: 0,
  moves: 0,
  AddEventListener(el: any, type: string, fn: any) {
    this.listeners.push({ el, type, id: this.nextId, fn });
    return this.nextId++;
  },
  RemoveEventListener(_el: any, _type: string, id: number) {
    this.listeners = this.listeners.filter((l) => l.id !== id);
  },
  RequestViewport(el: any) {
    this.requested.add(el);
  },
  SetListPosition(el: any, position: number, count: number) {
    el.position = [position, count];
  },
  of(el: any): any[] {
    if (!this.content.has(el)) this.content.set(el, []);
    return this.content.get(el);
  },
  InsertContent(parent: any, item: any, index: number) {
    this.moves++;
    this.RemoveContent(parent, item);
    this.of(parent).splice(index, 0, item);
  },
  RemoveContent(parent: any, item: any) {
    const items = this.of(parent);
    if (items.includes(item)) items.splice(items.indexOf(item), 1);
  },
  ClearContent(parent: any) {
    this.of(parent).length = 0;
  },
  FlushContent() {},
  ScrollTop() {
    return this.top;
  },
  ScrollHeight: (): number => 1e6,
  ClientHeight: () => 300,
  ScrollTo(_el: any, _left: number, top: number) {
    this.top = top;
  },
  ScrollIntoView(el: any, _block: number, _inline: number, smooth: boolean) {
    this.scrolls.push(smooth);
    const list = [...this.content.keys()].find((k) => this.of(k).includes(el));
    this.top = this.boxes(list).get(el).y;
  },
  heightOf(el: any): number {
    const inner = this.of(el)[0];
    return el.spacer?.spacerHeight ?? el.height ?? inner?.height ?? 0;
  },
  boxes(list: any) {
    let y = 0;
    const out = new Map<any, { y: number; h: number }>();
    for (const el of this.of(list)) {
      const h = this.heightOf(el);
      out.set(el, { y, h });
      y += h;
    }
    return out;
  },
}));
vi.mock('../panel-helpers', async (importOriginal) => ({ ...(await importOriginal<object>()), masonEngine: () => engine, masonDelegate: (_: string, fn: any) => fn, arrayBufferOf: (b: any) => b }));
vi.mock('../winui', () => ({ Xaml: {}, XAML_NS: 'Microsoft.UI.Xaml' }));
vi.mock('../view', () => ({
  View: class {
    _styleHelper: any = {};
    _view = { spacer: this };
  },
}));

import { ObservableArray } from '@nativescript/core';
import { native_, style_ } from '../symbols';
import { OrderedList } from './index.windows';

// Core reads weak references with the runtime's `get`.
(WeakRef.prototype as any).get ??= WeakRef.prototype.deref;

const height = (item: any) => (typeof item === 'object' ? item.h : 50);
let made = 0;

function row() {
  made++;
  const native: any = { height: 0, Children: {} };
  return { native, nativeViewProtected: native, _view: native, parent: undefined, bindingContext: undefined } as any;
}

function list(items: any, props: any = {}) {
  const view = new OrderedList() as any;
  const native = { Children: {} };
  view[native_] = native;
  view[style_] = { display: 'block', overflowY: 'auto' };
  view._addView = (child: any) => (child.parent = view);
  view._removeView = (child: any) => {
    view._removeViewFromNativeVisualTree(child);
    child.parent = undefined;
  };
  view._masonAdoptForeign = view._masonForgetNativeChild = () => {};
  view._defaultTemplate.createView = row;
  view.itemTemplate = 'row';
  view._prepareItem = (item: any, index: number) => {
    const data = view._getDataItem(index);
    item.bindingContext = data;
    item.native.height = height(data);
  };
  Object.assign(view, props);
  view.initNativeView();
  view.items = items;
  settle(view);
  return view;
}

/** Runs layouts until nothing asks for another, as a frame does. */
function settle(view: any) {
  const native = view[native_];
  let passes = 0;
  do {
    if (++passes > 6) throw new Error('never settles');
    engine.requested.delete(native);
    report(view);
  } while (engine.requested.has(native));
  return passes;
}

function report(view: any) {
  const boxes = [...engine.boxes(view[native_]).values()];
  const total = boxes.reduce((sum, b) => sum + b.h, 0);
  engine.top = Math.max(0, Math.min(engine.top, total - VIEW));
  const data = [engine.top, engine.top + VIEW, 400, total, ...boxes.flatMap((b) => [b.y, b.h, 0, 0])].join(' ');
  for (const l of engine.listeners) if (l.el === view[native_] && l.type === 'mason:viewport') l.fn({ Data: data });
}

function scroll(view: any, top: number) {
  engine.top = top;
  return settle(view);
}

const shown = (view: any) =>
  engine
    .of(view[native_])
    .filter((n) => n.position)
    .map((n) => n.position[0] - 1);
/** The items on screen, with where each starts relative to its top. */
const onScreen = (view: any) => [...engine.boxes(view[native_])].filter(([el, b]) => el.position && b.y + b.h > engine.top && b.y < engine.top + VIEW).map(([el, b]) => [el.position[0] - 1, b.y - engine.top]);
const total = (view: any) => [...engine.boxes(view[native_]).values()].reduce((sum, b) => sum + b.h, 0);
const numbers = (n: number) => Array.from({ length: n }, (_, i) => i);

beforeEach(() => {
  engine.content.clear();
  engine.listeners = [];
  engine.requested.clear();
  engine.scrolls = [];
  engine.top = engine.moves = 0;
  made = 0;
});

describe('the desktop list', () => {
  it('makes only the rows near view, and is as tall as all of them', () => {
    const view = list(numbers(10000));
    expect(shown(view)).toEqual(numbers(11));
    expect(total(view)).toBe(500000);
    expect(view._childrenCount).toBe(made);
  });

  it('reuses rows as it scrolls', () => {
    const view = list(numbers(10000));
    for (let top = 0; top <= 20000; top += 60) {
      scroll(view, top);
      const first = Math.floor(top / 50);
      expect(onScreen(view)[0]).toEqual([first, first * 50 - top]);
      expect(onScreen(view).length).toBeGreaterThanOrEqual(6);
    }
    expect(made).toBeLessThan(25);
    expect(view._cells.size).toBe(made);
    expect(scroll(view, 499700)).toBeLessThanOrEqual(2);
    expect(onScreen(view).map(([i]) => i)).toEqual([9994, 9995, 9996, 9997, 9998, 9999]);
  });

  it('leaves the rows alone while enough of them exist', () => {
    const view = list(numbers(100));
    engine.moves = 0;
    scroll(view, 40);
    expect(engine.moves).toBe(0);
  });

  it('keeps what is on screen in place while the heights above are found out', () => {
    const items = numbers(400).map((i) => ({ h: 20 + ((i * 37) % 90) }));
    const view = list(items);
    scroll(view, 9000);
    let [at] = onScreen(view);
    for (let step = 0; step < 400 && engine.top > 0; step++) {
      const before = new Map(onScreen(view) as any);
      scroll(view, engine.top - 45);
      const now = onScreen(view);
      const same = now.find(([i]) => before.has(i));
      if (engine.top > 0) expect(Math.abs(same[1] - (before.get(same[0]) as number) - 45)).toBeLessThan(1);
      at = now[0];
    }
    expect(at).toEqual([0, 0]);
    expect(engine.of(view[native_])[0].spacer.spacerHeight).toBe(0);
  });

  it('numbers rows by item', () => {
    const view = list(numbers(500));
    scroll(view, 10000);
    const native = engine.of(view[native_]).find((n) => n.position?.[0] === 201);
    expect(native.position).toEqual([201, 500]);
    expect(engine.heightOf(native)).toBe(50);
  });

  it('scrolls to rows that do not exist yet', () => {
    const items = numbers(1000).map((i) => ({ h: 30 + (i % 5) * 20 }));
    const view = list(items);
    view.scrollToIndex(700);
    settle(view);
    expect(onScreen(view)[0]).toEqual([700, 0]);
    expect(engine.scrolls).toEqual([false]);
    view.scrollToIndexAnimated(20);
    settle(view);
    // Jumped close, then animated.
    engine.requested.add(view[native_]);
    settle(view);
    expect(engine.scrolls).toEqual([false, true]);
    expect(onScreen(view)[0]).toEqual([20, 0]);
    view.scrollToIndex(999);
    settle(view);
    const atEnd = onScreen(view);
    const scrollsBefore = engine.scrolls.length;
    expect(atEnd.at(-1)?.[0]).toBe(999);
    view.scrollToIndex(5000);
    expect(settle(view)).toBe(1);
    expect(onScreen(view)).toEqual(atEnd);
    expect(engine.scrolls).toHaveLength(scrollsBefore);
  });

  it('asks for more once each time the end comes near', () => {
    const more = vi.fn();
    const items = new ObservableArray(numbers(30));
    const view = list(items);
    view.on('loadMoreItems', more);
    scroll(view, 300);
    expect(more).not.toHaveBeenCalled();
    scroll(view, 1100);
    scroll(view, 1200);
    expect(more).toHaveBeenCalledOnce();
    items.push(...numbers(30));
    settle(view);
    expect(more).toHaveBeenCalledOnce();
    scroll(view, 2700);
    expect(more).toHaveBeenCalledTimes(2);
  });

  it('fills the screen when each page is short', () => {
    const items = new ObservableArray([0]);
    const view = list(items, {});
    view.on('loadMoreItems', () => items.length < 40 && items.push(...numbers(4)));
    view.refresh();
    items.push(1);
    settle(view);
    expect(items.length).toBeGreaterThan(8);
  });

  it('moves rows with their items', () => {
    const items = new ObservableArray(numbers(200));
    const view = list(items);
    const loading = vi.fn();
    const cellAt = (slot: number) => {
      const container = engine.of(view[native_]).find((n) => n.position?.[0] === slot);
      expect(container).toBeDefined();
      const cell = [...view._cells.keys()].find((v: any) => v.native === engine.of(container)[0]);
      expect(cell).toBeDefined();
      return cell;
    };
    scroll(view, 5000);
    const before = made;
    view.on('itemLoading', loading);
    items.unshift(-3, -2, -1);
    settle(view);
    expect(onScreen(view)[0]).toEqual([103, 0]);
    expect(cellAt(104).bindingContext).toBe(100);
    expect(made).toBeLessThanOrEqual(before + 2);

    loading.mockClear();
    items.splice(103, 1);
    settle(view);
    expect(onScreen(view)[0][0]).toBe(103);
    loading.mockClear();
    items.setItem(104, 'x');
    settle(view);
    expect(loading.mock.calls.some(([e]) => e.index === 104)).toBe(true);
    expect(cellAt(105).bindingContext).toBe('x');
    items.splice(0, items.length);
    settle(view);
    expect(shown(view)).toEqual([]);
    expect(total(view)).toBe(0);
    expect(view._cells.size).toBeLessThanOrEqual(8);
  });

  it('binds only the rows a change reaches', () => {
    const items = new ObservableArray(numbers(200));
    const view = list(items);
    const seen: number[] = [];
    view.on('itemLoading', (e: any) => seen.push(e.index));
    items.push(200);
    settle(view);
    expect(seen).toEqual([]);
    items.setItem(3, 99);
    settle(view);
    expect(seen).toEqual([3, 4, 5, 6, 7, 8, 9, 10]);
  });

  it('keeps the focused row while it is out of view', () => {
    const view = list(numbers(1000));
    const focused = [...view._cells.keys()].find((v: any) => v.bindingContext === 2) as any;
    view._focused = focused;
    scroll(view, 20000);
    expect(focused.bindingContext).toBe(2);
    expect(shown(view)[0]).toBe(2);
    expect(onScreen(view)[0]).toEqual([400, 0]);
    expect(total(view)).toBe(50000);
    view._focused = undefined;
    scroll(view, 21000);
    expect(shown(view)[0]).toBeGreaterThan(2);
  });

  it('finds the focused row from the event', () => {
    const view = list(numbers(1000));
    const [focused] = view._cells.keys();
    const raise = (type: string) => engine.listeners.filter((l) => l.type === type).forEach((l) => l.fn({ Type: type, Target: focused.native }));
    raise('focusin');
    expect(view._focused).toBe(focused);
    scroll(view, 20000);
    expect(focused.bindingContext).toBe(0);
    raise('focusout');
    expect(view._focused).toBeUndefined();
  });

  it('gives a grid every item and no spacers', () => {
    const view = list(numbers(300), {});
    view[style_].display = 'grid';
    view.refresh();
    settle(view);
    expect(shown(view)).toEqual(numbers(300));
    expect(engine.of(view[native_])).toHaveLength(300);
  });

  it('gives each template its own rows', () => {
    const dispose = vi.fn();
    const templates = ['a', 'b'].map((key) => ({ key, createView: () => Object.assign(row(), { key }) }));
    const view = list(numbers(300), { itemTemplates: templates, itemTemplateSelector: (item: number) => (item % 2 ? 'a' : 'b') });
    view.on('itemDisposed', dispose);
    scroll(view, 5000);
    for (const v of view._cells.keys()) if (v.bindingContext >= 100) expect(v.key).toBe(v.bindingContext % 2 ? 'a' : 'b');
    expect(dispose).not.toHaveBeenCalled();
    view.itemTemplates = templates.map((t) => ({ ...t }));
    settle(view);
    expect(dispose).toHaveBeenCalled();
    expect(onScreen(view)[0]).toEqual([100, 0]);
  });

  it('shows the view a handler supplies, and drops the one it replaces', () => {
    const dispose = vi.fn();
    const view = list([1, 2, 3]);
    view.on('itemDisposed', dispose);
    const own = row();
    view.on('itemLoading', (e: any) => e.index === 1 && (e.view = own));
    view.refresh();
    settle(view);
    expect(own.bindingContext).toBe(2);
    expect(dispose).toHaveBeenCalledOnce();
    expect(shown(view)).toEqual([0, 1, 2]);
  });

  it('places plain views in a block of their own', () => {
    const view = list(numbers(3), {});
    const native = engine.of(view[native_])[1];
    expect(native.spacer).toBeDefined();
    expect(engine.of(native)).toHaveLength(1);
  });

  it('drops every row with its native view', () => {
    const dispose = vi.fn();
    const view = list(numbers(100));
    view.on('itemDisposed', dispose);
    expect(engine.listeners.map((l) => l.type).sort()).toEqual(['focusin', 'focusout', 'mason:viewport']);
    view.disposeNativeView();
    expect(dispose).toHaveBeenCalledTimes(made);
    expect(view._cells.size).toBe(0);
    expect(engine.listeners).toEqual([]);
  });

  it('finishes an animated scroll when the pre-jump stays far away', () => {
    const view = list(numbers(1000));
    const scrollHeight = engine.ScrollHeight;
    engine.ScrollHeight = () => VIEW;
    try {
      view.scrollToIndexAnimated(700);
      settle(view);
      expect(engine.scrolls).toEqual([]);
      engine.requested.add(view[native_]);
      settle(view);
      expect(engine.scrolls).toEqual([true]);
      expect(view._target).toBeUndefined();
      expect(onScreen(view)[0]).toEqual([700, 0]);
    } finally {
      engine.ScrollHeight = scrollHeight;
    }
  });
});
