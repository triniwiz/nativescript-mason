import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ViewBase } from './common';
import { getComputedStyle } from './computed-style';
import { native_ } from './symbols';
import { Button } from './button';
import { Div, Span } from './web';

const weakRef = WeakRef.prototype as any;
weakRef.get ??= function (this: WeakRef<object>) {
  return this.deref();
};

function make(Element: any, style: Record<string, unknown> = {}, css: Record<string, unknown> = {}): any {
  const element = new Element();
  Object.defineProperty(element, '_styleHelper', { value: { display: 'block', ...css } });
  Object.assign(element.style, style);
  Object.defineProperty(element, native_, { value: {} });
  return element;
}

beforeEach(() => {
  vi.spyOn(ViewBase, 'preflight', 'get').mockReturnValue(false);
  const Geometry = { offsetBox: () => '0 0 140 82 1 2 3 4 10 20 10 20' };
  vi.stubGlobal('org', { nativescript: { mason: { masonkit: { Geometry } } } });
});

describe('getComputedStyle', () => {
  it('gives laid out sizes in px', () => {
    const style = getComputedStyle(make(Div, {}, { boxSizing: 'content-box' }));
    expect([style.width, style.height, style.padding, style.borderWidth]).toEqual(['94px', '58px', '10px 20px', '1px 2px 3px 4px']);
    expect(getComputedStyle(make(Div)).width).toBe('140px');
    expect(getComputedStyle(make(Span, {}, { display: 'inline' })).width).toBe('auto');
  });

  it('resolves colors, inheriting color but not into a button', () => {
    const root = make(Div, { color: 'red' });
    const [text, button] = [make(Div, { borderTopColor: 'rgba(0, 0, 255, 0.5)' }), make(Button)];
    root.addChild(text);
    root.addChild(button);
    expect(getComputedStyle(text).color).toBe('rgb(255, 0, 0)');
    expect(getComputedStyle(text).borderTopColor).toBe('rgba(0, 0, 255, 0.5)');
    expect(getComputedStyle(text).borderLeftColor).toBe('rgb(255, 0, 0)');
    expect(getComputedStyle(text).backgroundColor).toBe('rgba(0, 0, 0, 0)');
    expect(getComputedStyle(button).color).toBe('rgb(0, 0, 0)');
  });

  it('reads by property name and fills in initial values', () => {
    const style = getComputedStyle(make(Div, {}, { overflowX: 'visible', overflowY: 'scroll', direction: 'inherit' }));
    expect(style.getPropertyValue('overflow-x')).toBe('auto');
    expect([style.overflow, style.opacity, style.zIndex, style.direction, style.transitionDuration]).toEqual(['auto scroll', '1', 'auto', 'ltr', '0s']);
    expect(() => ((style as any).width = '1px')).toThrow(TypeError);
  });

  it('keeps helper CSS px unscaled, scales core px and helper letterSpacing, and guards absent pseudo margins', () => {
    const mason = make(Div, {}, { top: { value: 24, unit: 'px' }, letterSpacing: 6, fontSize: 18 });
    const masonStyle = getComputedStyle(mason);
    expect([masonStyle.top, masonStyle.letterSpacing, masonStyle.fontSize]).toEqual(['24px', '2px', '18px']);

    const core = { style: { minHeight: { value: 36, unit: 'px' }, minWidth: { value: 20, unit: 'dip' } } };
    const coreStyle = getComputedStyle(core);
    expect([coreStyle.minHeight, coreStyle.minWidth]).toEqual(['12px', '20px']);

    const before = getComputedStyle(mason, '::before');
    const after = getComputedStyle(mason, '::after');
    expect([before.marginTop, after.margin]).toEqual(['0px', '0px']);
  });
});
