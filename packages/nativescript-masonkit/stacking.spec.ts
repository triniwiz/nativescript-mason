import { describe, expect, it } from 'vitest';
import { unsetValue } from '@nativescript/core/ui/core/properties';
import { coreHost, masonHost } from '../../tools/testing/mason-test-kit/style-hosts';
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
