import { describe, expect, it } from 'vitest';
import { encodeImage, encodeWindowsBorderImage, encodeWindowsMask, urlOf, type WindowsMaskContext } from './mask';

const ctx: WindowsMaskContext = {
  length: (token) => (token.endsWith('px') ? parseFloat(token) : token.endsWith('rem') ? parseFloat(token) * 16 : undefined),
  color: (value) => (value === 'black' ? 0xff000000 : value === 'transparent' ? 0 : null),
  linear: () => ({ angle: 180, offsets: [0.4, 1], colors: [0xff000000, 0] }),
  radial: () => null,
  source: (url) => url.replace('~/', '/app/'),
};

const mask = (entries: Record<string, string>) => JSON.parse(encodeWindowsMask(new Map(Object.entries(entries)), ctx) || 'null');

describe('urlOf', () => {
  it('unquotes and keeps parentheses inside the quotes', () => {
    expect(urlOf(`url("data:image/svg+xml,<svg><path transform='scale(2)'/></svg>")`)).toBe("data:image/svg+xml,<svg><path transform='scale(2)'/></svg>");
    expect(urlOf('url(~/icon.png)')).toBe('~/icon.png');
  });
});

describe('encodeWindowsBorderImage', () => {
  it('defaults the slice to 100% and the width to the border widths', () => {
    const spec = JSON.parse(encodeWindowsBorderImage('linear-gradient(black, transparent) 1', ctx));
    expect(spec.mb.sl).toEqual([1, 0, 1, 0, 1, 0, 1, 0]);
    expect(spec.mb.w).toEqual([0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0]);
    expect(JSON.parse(encodeWindowsBorderImage('url(a.png)', ctx)).mb.sl).toEqual([100, 1, 100, 1, 100, 1, 100, 1]);
    expect(encodeWindowsBorderImage('none', ctx)).toBe('');
  });
});

describe('encodeWindowsMask', () => {
  it('is empty without an image, clip or border', () => {
    expect(encodeWindowsMask(new Map([['mask-image', 'none']]), ctx)).toBe('');
    expect(encodeWindowsMask(new Map([['clip-path', 'none']]), ctx)).toBe('');
  });

  it('sends the mask layer longhands and clip-path as written', () => {
    const spec = mask({ 'mask-image': 'url(~/a.svg), linear-gradient(black 40%, transparent)', 'mask-repeat': 'no-repeat', 'mask-composite': 'add, subtract', 'clip-path': 'circle(50%)' });
    expect(spec.m).toEqual(['url(~/a.svg), linear-gradient(black 40%, transparent)', '', '', 'no-repeat', '', '', '', 'add, subtract']);
    expect(spec.cp).toBe('circle(50%)');
  });

  it('carries mask-border', () => {
    const spec = mask({ 'mask-border-source': 'url(a.svg)', 'mask-border-slice': '6 fill', 'mask-border-width': '12px', 'mask-border-repeat': 'round' });
    expect(spec.m).toBeUndefined();
    expect(spec.mb.f).toBe(true);
    expect(spec.mb.sl).toEqual([6, 0, 6, 0, 6, 0, 6, 0]);
    expect(spec.mb.w).toEqual([1, 12, 0, 1, 12, 0, 1, 12, 0, 1, 12, 0]);
    expect(spec.mb.r).toEqual([3, 3]);
  });
});

describe('repeating gradients', () => {
  const stripes: WindowsMaskContext = {
    ...ctx,
    linear: () => ({ angle: 90, offsets: [0, 0.25], colors: [0xff000000, 0] }),
    radial: () => ({ cx: 0.5, cy: 0.5, rx: 0.5, ry: 0.5, offsets: [0, 0.25], colors: [0xff000000, 0] }),
  };
  const offsetsOf = (s: number[]) => s.filter((_, i) => i % 2 === 0);

  it('flags a repeating linear or radial gradient for the painter to wrap, with one period of stops', () => {
    const repeating = encodeImage('repeating-linear-gradient(90deg, black, transparent 25%)', stripes) as { s: number[]; rp?: number };
    expect(offsetsOf(repeating.s)).toEqual([0, 0.25]);
    expect(repeating.rp).toBe(1);
    const plain = encodeImage('linear-gradient(90deg, black, transparent 25%)', stripes) as { s: number[]; rp?: number };
    expect(plain.rp).toBeUndefined();
    const radial = encodeImage('repeating-radial-gradient(black, transparent 25%)', stripes) as { r: number[]; rp?: number };
    expect(radial.r).toEqual([0.5, 0.5]);
    expect(radial.rp).toBe(1);
  });

  it('sends length stops for the painter to place on the gradient line', () => {
    const lengths: WindowsMaskContext = {
      ...ctx,
      linear: () => ({ angle: 180, offsets: [0, 1 / 3, 2 / 3, 1], colors: [0xff000000, 0xff000000, 0, 0], positions: [null, null, null, null], lengths: [0, 20, 20, 40] }),
    };
    const g = encodeImage('repeating-linear-gradient(black 0 20px, transparent 20px 40px)', lengths) as { p?: unknown[]; l?: unknown[]; rp?: number };
    expect(g.l).toEqual([0, 20, 20, 40]);
    expect(g.p).toEqual([null, null, null, null]);
    expect(g.rp).toBe(1);
  });

  it('tiles a repeating conic gradient around the turn', () => {
    const g = encodeImage('repeating-conic-gradient(black 0deg, transparent 90deg)', ctx) as { s: number[] };
    expect(offsetsOf(g.s)).toContain(0.5);
    expect(offsetsOf(g.s).at(-1)).toBe(1);
  });

  it('repeats inside a border-image source', () => {
    const border = JSON.parse(encodeWindowsBorderImage('repeating-linear-gradient(90deg, black, transparent 25%) 1', stripes));
    expect(border.mb.i.rp).toBe(1);
  });
});
