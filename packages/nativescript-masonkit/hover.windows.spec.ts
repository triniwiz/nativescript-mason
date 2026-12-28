import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ViewBase } from './common';
import { cursorProperty, parseCursor } from './properties';
import { native_ } from './symbols';
import { A, Nav } from './web';

// NativeScript's WeakRef reads with get().
const weakRefProto = WeakRef.prototype as any;
weakRefProto.get ??= function (this: WeakRef<object>) {
  return this.deref();
};

const engine: Record<string, any> = { AddEventListener: vi.fn(() => 1), SetTabIndex: vi.fn(), SetAria: vi.fn(), SetCursor: vi.fn(), SetTitle: vi.fn() };
(globalThis as any).NativeScript = { Mason: { Mason: { Instance: () => engine }, EventListener: class {} } };
(globalThis as any).NSWinRT = { asDelegate: (_name: string, fn: any) => fn };

function attached(view: any) {
  view[native_] = {};
  view.initNativeView();
  return view;
}

beforeEach(() => {
  engine.SetCursor.mockClear();
  engine.SetTitle.mockClear();
});

describe('cursor', () => {
  it('reads keywords, and the one after any images', () => {
    expect(['pointer', ' Col-Resize ', 'url(a.png) 2 2, url("b,c.cur"), grab', 'nonsense', 'url(a.png)', ''].map(parseCursor)).toEqual(['pointer', 'col-resize', 'grab', '', '', '']);
    expect(cursorProperty.cssName).toBe('css:cursor');
  });

  it('goes to the native element, once there is one', () => {
    const view = new Nav() as any;
    view.style.cursor = 'pointer';
    expect(engine.SetCursor).not.toHaveBeenCalled();
    attached(view);
    expect(engine.SetCursor).toHaveBeenLastCalledWith(view[native_], 'pointer');
    view.style.cursor = 'wait';
    expect(engine.SetCursor).toHaveBeenLastCalledWith(view[native_], 'wait');
  });

  it('is a hand on a link unless its style says otherwise, and restores on unset', () => {
    const link = attached(new A());
    expect(engine.SetCursor).not.toHaveBeenCalled();
    link.href = '/a';
    expect(engine.SetCursor).toHaveBeenLastCalledWith(link[native_], 'pointer');
    link.style.cursor = 'help';
    expect(engine.SetCursor).toHaveBeenLastCalledWith(link[native_], 'help');
    link.style.cursor = '';
    expect(engine.SetCursor).toHaveBeenLastCalledWith(link[native_], 'pointer');
    link.href = '';
    expect(engine.SetCursor).toHaveBeenLastCalledWith(link[native_], '');
  });
});

describe('title', () => {
  it('is text, set before or after the native element', () => {
    const view = new ViewBase() as any;
    expect(view.title).toBe('');
    view.title = 'Save';
    attached(view);
    expect(engine.SetTitle).toHaveBeenLastCalledWith(view[native_], 'Save');
    view.title = null;
    expect(engine.SetTitle).toHaveBeenLastCalledWith(view[native_], '');
    expect(view.title).toBe('');
  });
});
