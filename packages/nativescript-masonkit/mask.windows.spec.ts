import { describe, expect, it } from 'vitest';
import { encodeWindowsMask } from './mask';

const mask = (entries: Record<string, string>) => JSON.parse(encodeWindowsMask(new Map(Object.entries(entries))) || 'null');

describe('encodeWindowsMask', () => {
  it('is empty without an image, clip or border', () => {
    expect(encodeWindowsMask(new Map([['mask-image', 'none']]))).toBe('');
    expect(encodeWindowsMask(new Map([['clip-path', 'none']]))).toBe('');
    expect(encodeWindowsMask(new Map([['mask-border-source', 'none']]))).toBe('');
  });

  it('sends the mask layer longhands and clip-path as written', () => {
    const spec = mask({ 'mask-image': 'url(~/a.svg), linear-gradient(black 40%, transparent)', 'mask-repeat': 'no-repeat', 'mask-composite': 'add, subtract', 'clip-path': 'circle(50%)' });
    expect(spec.m).toEqual(['url(~/a.svg), linear-gradient(black 40%, transparent)', '', '', 'no-repeat', '', '', '', 'add, subtract']);
    expect(spec.cp).toBe('circle(50%)');
    expect(spec.mb).toBeUndefined();
  });

  it('sends the mask-border longhands as written', () => {
    const spec = mask({ 'mask-border-source': 'url(a.svg)', 'mask-border-slice': '6 fill', 'mask-border-width': '12px', 'mask-border-repeat': 'round' });
    expect(spec.m).toBeUndefined();
    expect(spec.mb).toEqual(['url(a.svg)', '6 fill', '12px', '', 'round', '']);
  });
});
