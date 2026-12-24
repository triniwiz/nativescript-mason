import { describe, expect, it, vi } from 'vitest';
import { FocusEvent, KeyboardEvent, ViewBase } from './common';
import { native_ } from './symbols';
import { A } from './web';

vi.hoisted(() => {
  // The iOS modules look these up while loading.
  (globalThis as any).interop ??= new Proxy({}, { get: () => class {} });
  (globalThis as any).NSObject ??= class {
    static extend() {
      return class {};
    }
  };
});

const NO_TAB_INDEX = -0x80000000;

function attach<T extends ViewBase>(view: T) {
  const native = {
    mason_setTabIndex: vi.fn(),
    mason_focus: vi.fn(() => true),
    mason_blur: vi.fn(),
    mason_setFocusRing: vi.fn(),
    mason_addEventListener: vi.fn(),
  };
  view[native_] = native;
  Object.defineProperty(view, '_view', { value: native, configurable: true });
  return { view: view as any, native };
}

describe('keyboard focus', () => {
  it('hands the tab index over, and clears it', () => {
    const { view, native } = attach(new ViewBase());
    view.tabindex = '2';
    expect(native.mason_setTabIndex).toHaveBeenLastCalledWith(2);
    view.tabIndex = null;
    expect(native.mason_setTabIndex).toHaveBeenLastCalledWith(NO_TAB_INDEX);
  });

  it('makes a link a stop while it has an href', () => {
    const { view, native } = attach(new A());
    view.href = 'https://nativescript.org';
    expect(native.mason_setTabIndex).toHaveBeenLastCalledWith(0);
    view.href = '';
    expect(native.mason_setTabIndex).toHaveBeenLastCalledWith(NO_TAB_INDEX);
  });

  it('focuses and blurs the native element', () => {
    const { view, native } = attach(new ViewBase());
    expect(view.focus()).toBe(true);
    view.blur();
    expect(native.mason_blur).toHaveBeenCalledOnce();
  });

  it('gives up the ring for a focus style of its own', () => {
    const { view, native } = attach(new ViewBase());
    view._syncFocusRing('focus', true);
    expect(native.mason_setFocusRing).toHaveBeenLastCalledWith(false);
    view._syncFocusRing('focus', false);
    expect(native.mason_setFocusRing).toHaveBeenLastCalledWith(true);
  });

  it('reads the native event fields', () => {
    const { view: other, native } = attach(new ViewBase());
    (native as any).__masonOwner = new WeakRef(other);
    const key: any = new KeyboardEvent();
    key[native_] = { key: 'a', code: 'KeyA', repeat: true, metaKey: true };
    expect(key).toMatchObject({ key: 'a', code: 'KeyA', repeat: true, metaKey: true, ctrlKey: false });
    const focus: any = new FocusEvent();
    focus[native_] = { relatedTarget: native };
    expect(focus.relatedTarget).toBe(other);
  });
});
