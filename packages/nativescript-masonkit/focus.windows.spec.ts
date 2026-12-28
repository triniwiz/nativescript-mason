import { beforeEach, describe, expect, it, vi } from 'vitest';
import { FocusEvent, KeyboardEvent, ViewBase } from './common';
import { native_ } from './symbols';
import { A } from './web';

const NO_TAB_INDEX = -0x80000000;
const listeners = new Map<number, { el: any; type: string; fn: (event: any) => void }>();
let nextId = 1;
const engine: Record<string, any> = {
  AddEventListener: vi.fn((el: any, type: string, fn: (event: any) => void) => {
    listeners.set(nextId, { el, type, fn });
    return nextId++;
  }),
  RemoveEventListener: vi.fn((_el: any, _type: string, id: number) => listeners.delete(id)),
  SetTabIndex: vi.fn(),
  Focus: vi.fn(() => true),
  Blur: vi.fn(),
  IsFocusVisible: vi.fn(() => true),
  SetFocusRing: vi.fn(),
};

(globalThis as any).NativeScript = { Mason: { Mason: { Instance: () => engine }, EventListener: class {} } };
(globalThis as any).NSWinRT = { asDelegate: (_name: string, fn: any) => fn };

function attach(view: any, native: any = {}) {
  view[native_] = native;
  Object.defineProperty(view, '_view', { value: native, configurable: true });
  native.__masonOwner = new WeakRef(view);
  return view;
}

const element = () => attach(new ViewBase());

function raise(el: any, type: string, event: any = {}) {
  for (const l of [...listeners.values()]) if (l.el === el[native_] && l.type === type) l.fn({ Type: type, ...event });
}

beforeEach(() => {
  listeners.clear();
  for (const fn of Object.values(engine)) fn.mockClear();
});

describe('tabIndex and focus', () => {
  it('hands the tab index over, and clears it', () => {
    const view = element();
    expect(view.tabIndex).toBe(-1);
    view.tabindex = '2';
    expect(view.tabIndex).toBe(2);
    expect(engine.SetTabIndex).toHaveBeenLastCalledWith(view[native_], 2);
    view.tabIndex = null;
    expect(view.tabIndex).toBe(-1);
    expect(engine.SetTabIndex).toHaveBeenLastCalledWith(view[native_], NO_TAB_INDEX);
  });

  it('rejects non-finite numbers and blank whitespace strings in tabIndex', () => {
    const view = element();
    for (const bad of [Infinity, -Infinity, NaN, '   ', '\t\n', 'Infinity']) {
      view.tabIndex = 2;
      view.tabIndex = bad as any;
      expect(view.tabIndex).toBe(-1);
      expect(engine.SetTabIndex).toHaveBeenLastCalledWith(view[native_], NO_TAB_INDEX);
    }
  });

  it('makes a link a stop while it has an href', () => {
    const link = attach(new A());
    link.href = 'https://nativescript.org';
    expect(link.tabIndex).toBe(0);
    expect(engine.SetTabIndex).toHaveBeenLastCalledWith(link[native_], 0);
    link.href = '';
    expect(engine.SetTabIndex).toHaveBeenLastCalledWith(link[native_], NO_TAB_INDEX);
  });

  it('focuses and blurs through the engine', () => {
    const view = element();
    expect(view.focus()).toBe(true);
    view.blur();
    expect(engine.Blur).toHaveBeenCalledWith(view[native_]);
  });
});

describe('key and focus events', () => {
  it('reads the key fields and the other element', () => {
    const view = element();
    const other = element();
    const seen: any[] = [];
    for (const type of ['keyup', 'focusin']) view.addEventListener(type, (e: any) => seen.push(e));
    raise(view, 'keyup', { Key: 'a', Code: 'KeyA', ShiftKey: true });
    raise(view, 'focusin', { RelatedTarget: other[native_] });
    expect(seen[0]).toBeInstanceOf(KeyboardEvent);
    expect(seen[0]).toMatchObject({ key: 'a', code: 'KeyA', shiftKey: true });
    expect(seen[1]).toBeInstanceOf(FocusEvent);
    expect(seen[1].relatedTarget).toBe(other);
  });

  it('removes only the listener asked for when one function serves several', () => {
    const [a, b] = [element(), element()];
    const fn = vi.fn();
    for (const view of [a, b]) for (const type of ['keydown', 'keyup']) view.addEventListener(type, fn);
    a.removeEventListener('keydown', fn);
    expect([...listeners.values()].map((l) => [l.el === a[native_] ? 'a' : 'b', l.type])).toEqual([
      ['a', 'keyup'],
      ['b', 'keydown'],
      ['b', 'keyup'],
    ]);
  });
});

describe('focus states', () => {
  it('follows focus, and :focus-visible only when it shows', () => {
    const view = element();
    view._focusHandler(true);
    view._focusVisibleHandler(true);
    raise(view, 'focus');
    expect([...view.cssPseudoClasses]).toEqual(expect.arrayContaining(['focus', 'focus-visible']));
    raise(view, 'blur');
    engine.IsFocusVisible.mockReturnValueOnce(false);
    raise(view, 'focus');
    expect(view.cssPseudoClasses.has('focus')).toBe(true);
    expect(view.cssPseudoClasses.has('focus-visible')).toBe(false);
  });

  it('drops the default ring while either state is styled', () => {
    const view = element();
    view._focusHandler(true);
    view._focusVisibleHandler(true);
    view._focusHandler(false);
    expect(engine.SetFocusRing).toHaveBeenLastCalledWith(view[native_], false);
    view._focusVisibleHandler(false);
    expect(engine.SetFocusRing).toHaveBeenLastCalledWith(view[native_], true);
  });

  it('keeps :focus-within while focus moves inside', () => {
    const [outer, inner, elsewhere] = [element(), element(), element()];
    inner.parent = outer;
    outer._focusWithinHandler(true);
    raise(outer, 'focusin');
    raise(outer, 'focusout', { RelatedTarget: inner[native_] });
    expect(outer.cssPseudoClasses.has('focus-within')).toBe(true);
    raise(outer, 'focusout', { RelatedTarget: elsewhere[native_] });
    expect(outer.cssPseudoClasses.has('focus-within')).toBe(false);
  });
});
