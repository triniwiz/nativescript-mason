import { afterEach, describe, expect, it } from 'vitest';
import { configureMasonHost, pureArgbToHex, pureJoinPath, pureParseColor, resetMasonHost } from './host';
import { parseLength, parsePercentLength } from './types';
import { Style } from './style';

function makeStyle() {
  const buf = new ArrayBuffer(920);
  const view = new DataView(buf);
  view.setUint32(320, 1, true); // REF_COUNT = 1
  const s = new Style() as any;
  s.style_view = view;
  s.i8View = new Int8Array(buf);
  s.u8View = new Uint8Array(buf);
  s.inBatch = true;
  return { s, view };
}

afterEach(() => {
  resetMasonHost();
});

describe('pureParseColor & pureArgbToHex', () => {
  it('strictly rejects trailing junk, trailing commas, empty slash, and mixed comma/slash syntax', () => {
    const invalid = [
      'rgb(255px, 0, 0)',
      'rgb(100foo, 0, 0)',
      'rgb(255, 0, 0, 0.5abc)',
      'hsl(120deg, 50px, 50%)',
      'hsl(120deg, 50%abc, 50%)',
      'hsl(120degabc, 100%, 50%)',
      'hsl(120, 100%, 50%, 0.5xyz)',
      'hsl(120, 50, 50)',
      'hsl(120, %, 50%)',
      'rgb(255 0 0 /)',
      'rgb(255, 0, 0,)',
      'rgb(255, 0, 0 / 0.5)',
      'rgb(255 0 0 0.5)',
      'rgb(from red r g b)',
      '#+12345',
      '',
    ];
    for (const input of invalid) {
      expect(pureParseColor(input), input).toBeNull();
    }
  });

  it('parses valid CSS Color 4 hex, rgb/rgba, hsl/hsla, and named colors', () => {
    expect(pureParseColor('RGB( 255 , 0 , 0 )')).toMatchObject({ r: 255, g: 0, b: 0, a: 255, hex: '#FF0000' });
    expect(pureParseColor('rgb(-10, 300, 128)')).toMatchObject({ r: 0, g: 255, b: 128, a: 255 });
    expect(pureParseColor('rgb(1e2, 0, 0)')).toMatchObject({ r: 100, g: 0, b: 0, a: 255 });
    expect(pureParseColor('rgb(255 0 0 / 50%)')).toMatchObject({ r: 255, g: 0, b: 0, a: 128 });
    expect(pureParseColor('hsl(120, 100%, 50%)')).toMatchObject({ r: 0, g: 255, b: 0, a: 255, hex: '#00FF00' });
    expect(pureParseColor('hsl(120deg 100% 50% / 0.5)')).toMatchObject({ r: 0, g: 255, b: 0, a: 128 });
    expect(pureParseColor('#FF000080')).toMatchObject({ r: 255, g: 0, b: 0, a: 128, argb: 0x80ff0000, hex: '#FF000080' });
    expect(pureParseColor('#00000000')).toMatchObject({ r: 0, g: 0, b: 0, a: 0, argb: 0, hex: '#00000000' });
  });

  it('round-trips pureArgbToHex through pureParseColor for opaque and translucent colors', () => {
    for (const argb of [0xffff0000, 0x80ff0000, 0x00123456, 0x00000000, 0x40abcdef, 0xffffffff]) {
      const hex = pureArgbToHex(argb);
      const parsed = pureParseColor(hex);
      expect(parsed, `argb=0x${argb.toString(16)} hex=${hex}`).not.toBeNull();
      expect(parsed!.argb).toBe(argb >>> 0);
    }
    expect(pureArgbToHex(0x80ff0000)).toBe('#FF000080');
    expect(pureArgbToHex(0xffff0000)).toBe('#FF0000');
  });

  it('joins path segments via exported pureJoinPath', () => {
    expect(pureJoinPath('/app/', '/fonts', 'a.ttf')).toBe('/app/fonts/a.ttf');
    expect(pureJoinPath('C:\\app\\', 'fonts', 'a.ttf')).toBe('C:\\app\\fonts\\a.ttf');
  });
});

describe('parseLength, parsePercentLength & Style.gap', () => {
  it('parses dppx, px, dip, rem, and % accurately and rejects trailing junk', () => {
    expect(parseLength('10dppx')).toEqual({ unit: 'dppx', value: 10 });
    expect(parsePercentLength('10dppx')).toEqual({ unit: 'dppx', value: 10 });
    expect(parseLength('10px')).toEqual({ unit: 'px', value: 10 });
    expect(parseLength('10dip')).toEqual({ unit: 'dip', value: 10 });
    expect(parseLength('2rem')).toBe(32);
    expect(parsePercentLength('10%')).toEqual({ unit: '%', value: 0.1 });

    for (const bad of ['10vw', '10pxabc', '10px 20px', '2rempx', '10%']) {
      expect(() => parseLength(bad), bad).toThrow(/Invalid value/);
    }
    expect(() => parsePercentLength('50%abc')).toThrow(/Invalid value/);
  });

  it('makes Style.gap = "10dppx" and Style.gap = "10%" match Style.rowGap / columnGap', () => {
    configureMasonHost({ getDisplayDensity: () => 2 });

    const a = makeStyle().s;
    const b = makeStyle().s;
    a.gap = '10dppx';
    b.rowGap = '10dppx';
    b.columnGap = '10dppx';
    expect(a.rowGap).toEqual(b.rowGap);
    expect(a.columnGap).toEqual(b.columnGap);
    expect(a.gap).toBe(b.gap);

    a.gap = '10%';
    b.rowGap = '10%';
    b.columnGap = '10%';
    expect((a.rowGap as any).unit).toBe('%');
    expect((a.rowGap as any).value).toBeCloseTo(0.1, 6);
    expect((a.columnGap as any).unit).toBe('%');
    expect((a.columnGap as any).value).toBeCloseTo(0.1, 6);
    expect(a.rowGap).toEqual(b.rowGap);
    expect(a.gap).toBe(b.gap);

    a.gap = '12px 25%';
    expect(a.rowGap).toEqual({ unit: 'px', value: 12 });
    expect((a.columnGap as any).unit).toBe('%');
    expect((a.columnGap as any).value).toBeCloseTo(0.25, 6);
    expect(a.gap).toBe('12px 25%');
  });
});
