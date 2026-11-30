import { describe, expect, it } from 'vitest';
import { fontSizeProperty } from '@nativescript/core/ui/styling/style-properties';
import { ViewBase } from './common';
import { uaFontScale_ } from './symbols';

// core's ValueSource
const INHERITED = 1;
const LOCAL = 3;

function view(source: number | undefined, parent?: any, scale?: number) {
  const v = Object.create(ViewBase.prototype) as any;
  // Parses like mason's Style: px strings become numbers, em stays relative.
  let stored: unknown;
  const helper = {
    get fontSize() {
      return stored;
    },
    set fontSize(v: unknown) {
      stored = typeof v === 'string' && v.endsWith('px') ? parseFloat(v) : typeof v === 'string' && v.endsWith('em') ? `${parseFloat(v)}%` : v;
    },
  };
  Object.defineProperty(v, '_styleHelper', { value: helper });
  Object.defineProperty(v, 'parent', { value: parent });
  Object.defineProperty(v, 'style', { value: { [fontSizeProperty.sourceKey]: source } });
  if (scale) v[uaFontScale_] = scale;
  return v;
}

const setFontSize = (v: any, value: unknown) => v[fontSizeProperty.setNative](value);
const H1 = 2;
const H2 = 1.5;

describe('font-size inherited by headings', () => {
  it('scales an inherited size by the heading UA em', () => {
    const root = view(LOCAL);
    const h2 = view(INHERITED, root, H2);
    setFontSize(h2, 20);
    expect(h2._styleHelper.fontSize).toBe(30);
  });

  it('gives a child of a heading the heading size', () => {
    const root = view(LOCAL);
    const h2 = view(INHERITED, root, H2);
    const span = view(INHERITED, h2);
    setFontSize(span, 20);
    expect(span._styleHelper.fontSize).toBe(30);
  });

  it('scales the raw CSS string core hands mason views', () => {
    const root = view(LOCAL);
    const h2 = view(INHERITED, root, H2);
    setFontSize(h2, '20px');
    expect(h2._styleHelper.fontSize).toBe(30);
  });

  it('keeps the em default for an inherited relative size', () => {
    const root = view(LOCAL);
    const h2 = view(INHERITED, root, H2);
    setFontSize(h2, '1.25em');
    expect(h2._styleHelper.fontSize).toEqual({ value: H2, unit: '%' });
  });

  it('compounds nested headings', () => {
    const root = view(LOCAL);
    const h1 = view(INHERITED, root, H1);
    const h2 = view(INHERITED, h1, H2);
    setFontSize(h2, 16);
    expect(h2._styleHelper.fontSize).toBe(48);
  });

  it('stops at the ancestor that set the size', () => {
    const outer = view(INHERITED, view(LOCAL), H1);
    const h2 = view(LOCAL, outer, H2);
    const span = view(INHERITED, h2);
    setFontSize(span, 12);
    expect(span._styleHelper.fontSize).toBe(12);
  });

  it('keeps an explicit heading size', () => {
    const h2 = view(LOCAL, view(LOCAL), H2);
    setFontSize(h2, 12);
    expect(h2._styleHelper.fontSize).toBe(12);
  });

  it('leaves inherited sizes alone without a heading', () => {
    const span = view(INHERITED, view(INHERITED, view(LOCAL)));
    setFontSize(span, 20);
    expect(span._styleHelper.fontSize).toBe(20);
  });

  it('restores the em default when the size is reset', () => {
    const h2 = view(undefined, view(LOCAL), H2);
    setFontSize(h2, undefined);
    expect(h2._styleHelper.fontSize).toEqual({ value: H2, unit: '%' });

    const span = view(undefined, view(LOCAL));
    setFontSize(span, undefined);
    expect(span._styleHelper.fontSize).toBeUndefined();
  });
});
