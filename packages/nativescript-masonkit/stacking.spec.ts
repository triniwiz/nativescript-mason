import { describe, expect, it } from 'vitest';
import { unsetValue } from '@nativescript/core/ui/core/properties';
import { zIndexProperty } from '@nativescript/core/ui/styling/style-properties';
import { coreHost, masonHost } from '../../tools/testing/mason-test-kit/style-hosts';
import { styleUnderTest } from '../../tools/testing/mason-test-kit/style-under-test';
import { ViewBase } from './common';
import { style_ } from './symbols';
import './properties';

describe('z-index', () => {
  it('tells 0 from auto', () => {
    const { under } = masonHost({ nativeViewProtected: {} });
    expect(under.style.hasZIndex).toBe(false);
    under.style.zIndex = 0;
    expect(under.style.hasZIndex).toBe(true);
    under.style.zIndex = undefined;
    expect(under.style.hasZIndex).toBe(false);
    expect(under.style.zIndex).toBe(0);
  });

  it('takes integers and auto from CSS and resets on unset', () => {
    const { view, style } = masonHost({ nativeViewProtected: {} });
    const read = (value: string) => {
      (style as any)['z-index'] = value;
      return (view.style as any).zIndex;
    };
    expect(['3', '-1', ' +2 ', 'auto', '1.5'].map(read)).toEqual([3, -1, 2, undefined, undefined]);
    (style as any)['z-index'] = '7';
    expect((view.style as any).zIndex).toBe(7);
    (style as any)['z-index'] = unsetValue;
    expect((view.style as any).zIndex).toBeUndefined();
  });

  it('stays a number on a plain view', () => {
    const { style } = coreHost();
    (style as any)['z-index'] = '4';
    expect((style as any).zIndex).toBe(4);
    (style as any)['z-index'] = 'auto';
    expect((style as any).zIndex).toBe(0);
  });

  it('clears the stacking flag when z-index is unset on a Mason view', () => {
    (WeakRef.prototype as any).get ??= WeakRef.prototype.deref;
    const under = styleUnderTest();
    class Box extends ViewBase {
      get _styleHelper() {
        return this[style_];
      }
    }
    const view = new Box() as any;
    view[style_] = under.style;
    view._suspendNativeUpdatesCount = 0;

    expect(view[zIndexProperty.getDefault]()).toBeUndefined();
    view.style['css:z-index'] = '5';
    expect([under.style.hasZIndex, under.style.zIndex]).toEqual([true, 5]);
    view.style['css:z-index'] = unsetValue;
    expect([under.style.hasZIndex, under.style.zIndex]).toEqual([false, 0]);
  });
});

describe('isolation', () => {
  it('leaves the z-index alone', () => {
    const { under } = masonHost({ nativeViewProtected: {} });
    under.style.zIndex = 4;
    under.style.isolation = 'isolate';
    expect([under.style.isolation, under.style.zIndex, under.style.hasZIndex]).toEqual(['isolate', 4, true]);
    under.style.isolation = 'auto';
    expect([under.style.isolation, under.style.hasZIndex]).toEqual(['auto', true]);
  });
});

describe('mix-blend-mode', () => {
  it('reads back what CSS sets', () => {
    const { view, style } = masonHost({ nativeViewProtected: {} });
    const read = (value: string) => {
      (style as any)['mix-blend-mode'] = value;
      return (view.style as any).mixBlendMode;
    };
    expect(['multiply', 'luminosity', 'normal'].map(read)).toEqual(['multiply', 'luminosity', 'normal']);
  });

  it('leaves the z-index alone', () => {
    const { under } = masonHost({ nativeViewProtected: {} });
    under.style.zIndex = 4;
    under.style.mixBlendMode = 'screen';
    expect([under.style.mixBlendMode, under.style.zIndex, under.style.hasZIndex]).toEqual(['screen', 4, true]);
    under.style.mixBlendMode = undefined;
    expect(under.style.mixBlendMode).toBe('normal');
  });
});
