import { beforeAll, describe, expect, it, vi } from 'vitest';
import { unsetValue } from '@nativescript/core';
import { backgroundInternalProperty } from '@nativescript/core/ui/styling/style-properties';
import { styleUnderTest } from '../../tools/testing/mason-test-kit/style-under-test';
import { style_ } from './symbols';
import { ViewBase } from './common';
import { Div } from './web';

const weakRef = WeakRef.prototype as any;
weakRef.get ??= function (this: WeakRef<object>) {
  return this.deref();
};

Object.defineProperty(Div.prototype, '_styleHelper', {
  get(this: any) {
    if (!this[style_]) this[style_] = styleUnderTest().style;
    return this[style_];
  },
});

beforeAll(() => {
  vi.spyOn(ViewBase, 'preflight', 'get').mockReturnValue(false);
});

function make() {
  const view: any = new Div();
  view._suspendNativeUpdatesCount = 0;
  // Core's own background needs a native view.
  view[backgroundInternalProperty.getDefault] = view[backgroundInternalProperty.setNative] = () => undefined;
  const image = vi.spyOn(view._styleHelper, 'backgroundImage', 'set');
  return { view, image: () => image.mock.lastCall?.[0] };
}

describe('style.background', () => {
  it('replaces the gradient a rule set', () => {
    const { view, image } = make();
    view.style['css:background-image'] = 'linear-gradient(red, blue)';
    view.style.background = 'linear-gradient(lime, white)';
    expect(image()).toBe('linear-gradient(lime, white)');
    expect(view.style.background).toBe('linear-gradient(lime, white)');
    view.style.background = 'red';
    expect(image()).toBe('none');
    expect(view.style.backgroundColor.hex).toBe('#FF0000');
  });

  it('wins over a rule that applies later', () => {
    const { view } = make();
    view.style.background = 'red';
    view.style['css:background-image'] = 'linear-gradient(red, blue)';
    view.style['css:background-color'] = 'blue';
    expect(view.style.backgroundImage).toBe('none');
    expect(view.style.backgroundColor.hex).toBe('#FF0000');
  });

  it('gives way to a longhand set after it, and to the rule once unset', () => {
    const { view, image } = make();
    view.style['css:background-image'] = 'linear-gradient(red, blue)';
    view.style.background = 'linear-gradient(lime, white) no-repeat';
    view.style.backgroundImage = 'linear-gradient(red, lime)';
    expect(image()).toBe('linear-gradient(red, lime)');
    expect(view.style.backgroundRepeat).toBe('no-repeat');
    vi.spyOn(view._cssState, '_getAppliedPropertyValue').mockImplementation((name) => (name === 'background-image' ? 'linear-gradient(red, blue)' : undefined));
    view.style.background = unsetValue;
    expect(image()).toBe('linear-gradient(red, blue)');
    expect(view.style.backgroundRepeat).toBeUndefined();
  });
});
