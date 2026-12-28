import { describe, expect, it } from 'vitest';
import { ImageBase, ViewBase } from './common';
import { H2 } from './web';

// NativeScript's Android WeakRef reads with get().
const weakRefProto = WeakRef.prototype as any;
weakRefProto.get ??= function (this: WeakRef<object>) {
  return this.deref();
};

const core = (view: any) => ({
  accessible: view.accessible,
  role: view.accessibilityRole,
  state: view.accessibilityState,
  label: view.accessibilityLabel,
});

describe("role and aria-* as core's accessibility properties", () => {
  it('makes a box with a role one element', () => {
    const view = new ViewBase() as any;
    view.role = 'button';
    view.ariaLabel = 'Close';
    expect(core(view)).toEqual({ accessible: true, role: 'button', state: undefined, label: 'Close' });
  });

  it('follows changes and clears what it set', () => {
    const view = new ViewBase() as any;
    view.role = 'checkbox';
    view.ariaChecked = 'false';
    expect(view.accessibilityState).toBe('unchecked');
    view.ariaChecked = true;
    expect(view.accessibilityState).toBe('checked');
    view.ariaChecked = 'mixed';
    expect(view.accessibilityState).toBeUndefined();
    view.ariaDisabled = true;
    expect(view.accessibilityState).toBe('disabled');
    view.role = null;
    view.ariaChecked = null;
    view.ariaDisabled = null;
    expect(view.accessible).toBeFalsy();
    expect(view.accessibilityRole).toBeUndefined();
    expect(view.accessibilityState).toBeUndefined();
  });

  it("leaves the app's own accessibility properties alone", () => {
    const view = new ViewBase() as any;
    view.accessibilityLabel = 'Mine';
    view.ariaDescription = 'More';
    expect(view.accessibilityLabel).toBe('Mine');
    expect(view.accessibilityHint).toBe('More');
  });

  it('describes an element by its title', () => {
    const view = new ViewBase() as any;
    view.title = 'Opens settings';
    expect(view.accessibilityHint).toBe('Opens settings');
    view.ariaDescription = 'More';
    expect(view.accessibilityHint).toBe('More');
    view.ariaDescription = null;
    view.title = '';
    expect(view.accessibilityHint).toBeUndefined();
  });

  it('keeps a heading one when it is labelled', () => {
    const heading = new H2() as any;
    heading.ariaLabel = 'Orders';
    expect(core(heading)).toMatchObject({ accessible: true, role: 'header', label: 'Orders' });
  });

  it('names an image by its alt and skips a decorative one', () => {
    const image = new ImageBase() as any;
    image.alt = 'A cat';
    expect(core(image)).toMatchObject({ accessible: true, role: 'image', label: 'A cat' });
    image.alt = '';
    expect(core(image)).toMatchObject({ accessible: false, role: undefined, label: undefined });
  });
});
