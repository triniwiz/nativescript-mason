import { afterEach, describe, expect, it, vi } from 'vitest';
import { View } from './view/index.ios';

// Core's gesture module declares an NSObject subclass while it loads.
vi.hoisted(() => {
  (globalThis as any).interop = { types: {} };
  (globalThis as any).NSObject = class {
    static extend() {
      return class {};
    }
  };
});

// A native removal skips core's layout, so the container asks for one (iOS only).
const weakRef = WeakRef.prototype as any;
weakRef.get ??= function (this: WeakRef<object>) {
  return this.deref();
};

afterEach(() => {
  vi.restoreAllMocks();
});

function container() {
  const view = new View() as any;
  const requestLayout = vi.spyOn(view, 'requestLayout').mockImplementation(() => {});
  return { view, requestLayout };
}

describe.runIf(__APPLE__)('core layout after a native removal', () => {
  it('is requested at once on a visible page', () => {
    const { view, requestLayout } = container();
    view.onLoaded();
    requestLayout.mockClear();
    view._masonRequestLayoutAfterRemoval();
    expect(requestLayout).toHaveBeenCalledTimes(1);
  });

  it('waits for a covered page to load again, then runs once', () => {
    const { view, requestLayout } = container();
    view.onLoaded();
    view.onUnloaded();
    requestLayout.mockClear();

    view._masonRequestLayoutAfterRemoval();
    view._masonRequestLayoutAfterRemoval();
    expect(requestLayout).not.toHaveBeenCalled();

    view.onLoaded();
    expect(requestLayout).toHaveBeenCalledTimes(1);

    view.onUnloaded();
    view.onLoaded();
    expect(requestLayout).toHaveBeenCalledTimes(1);
  });
});
