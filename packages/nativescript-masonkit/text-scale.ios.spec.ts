import { describe, expect, it, vi } from 'vitest';
import { ViewBase } from './common';

vi.hoisted(() => {
  // The iOS modules look these up while loading.
  (globalThis as any).interop ??= new Proxy({}, { get: () => class {} });
  (globalThis as any).NSObject ??= class {
    static extend() {
      return class {};
    }
  };
});

function make(settings: Record<string, unknown>, parent?: any) {
  const view: any = new ViewBase();
  const native = { mason_setTextScale: vi.fn() };
  Object.defineProperty(view, '_view', { value: native });
  Object.defineProperty(view, 'parent', { value: parent });
  Object.defineProperty(view, 'style', { value: { fontScaleInternal: 1.5, ...settings } });
  view._syncTextScale();
  return { view, sent: native.mason_setTextScale };
}

describe('text scale', () => {
  it('follows the system only where it is turned on', () => {
    expect(make({}).sent).toHaveBeenLastCalledWith(0);
    expect(make({ iosAccessibilityAdjustsFontSize: true }).sent).toHaveBeenLastCalledWith(1.5);
  });

  it('keeps to the limits', () => {
    expect(make({ iosAccessibilityAdjustsFontSize: true, iosAccessibilityMaxFontScale: 1.2 }).sent).toHaveBeenLastCalledWith(1.2);
    expect(make({ iosAccessibilityAdjustsFontSize: true, iosAccessibilityMinFontScale: 2 }).sent).toHaveBeenLastCalledWith(2);
  });

  it("leaves a child on its parent's scale, unless it differs", () => {
    const { view } = make({ iosAccessibilityAdjustsFontSize: true });
    expect(make({ iosAccessibilityAdjustsFontSize: true }, view).sent).toHaveBeenLastCalledWith(0);
    expect(make({}, view).sent).toHaveBeenLastCalledWith(1);
  });
});
