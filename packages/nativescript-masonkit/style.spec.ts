import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { styleUnderTest, type StyleUnderTest } from '../../tools/testing/mason-test-kit/style-under-test';
import { setScreenScale } from '../../tools/testing/mason-test-kit/ns-layout';
import { styleKey } from '../../tools/testing/mason-test-kit/style-keys';
import { setCssUnitContext } from './units';
import { style_ } from './symbols';
import { StyleWriteProperty } from './style-write-property';
import { refreshViewportUnits, textDecorationLineToCss } from './style';

const PADDING_BIT = 1n << 15n;
const BORDER_RADIUS_BIT = 1n << 41n;

// The unit contract these tests encode:
//
//   CSS `px` === 1 dip === 1 CSS pixel, exactly as on the web.
//   A bare number is also dip (NativeScript's convention, unchanged).
//   `dppx` is the escape hatch for a literal device pixel.
//
// Geometry buffers hold DEVICE pixels, so a dip input is multiplied by the
// screen scale. FONT_SIZE / LINE_HEIGHT / LETTER_SPACING buffers hold dip, so
// those are scale-invariant. Running the whole table at more than one scale is
// what makes a px/dip confusion visible at all — at scale 1 the two are
// indistinguishable, which is why several of these shipped.
const SCALES = [1, 2, 3];

// Offsets come from style.ts's own StyleKeys enum (see style-keys.ts) rather
// than a copy here: asserting against the real offset means a setter that writes
// the right number into the wrong slot still fails, and the table can't drift.
const K = new Proxy({} as Record<string, number>, { get: (_t, name: string) => styleKey(name) });

/** Dimension/LengthPercentage type discriminants, per parseDimension in style.ts. */
const TYPE_POINTS_DIM = 1;
const TYPE_PERCENT_DIM = 2;
/** LengthPercentage (padding, gap) swaps 0/1: 0 = points, 1 = percent. */
const TYPE_POINTS_LP = 0;

type Case = {
  /** Property to assign. */
  prop: string;
  /** Value to assign. */
  input: unknown;
  /** Offset of the f32 the setter should land in. */
  valueOffset: number;
  /** Expected f32, given the screen scale. */
  expected: (scale: number) => number;
  /** Offset + expected value of the type discriminant, when it should be checked. */
  typeOffset?: number;
  typeValue?: number;
};

/** A CSS-pixel length: scales with the device, whatever spelling was used. */
function cssPx(n: number) {
  return (scale: number) => n * scale;
}
/** A dip-invariant length: buffer stores dip, so the same at every scale. */
function dipConstant(n: number) {
  return () => n;
}

const GEOMETRY: Case[] = [
  // --- width: every spelling of "100 CSS pixels" must land identically -------
  { prop: 'width', input: '100px', valueOffset: K.WIDTH_VALUE, expected: cssPx(100), typeOffset: K.WIDTH_TYPE, typeValue: TYPE_POINTS_DIM },
  { prop: 'width', input: 100, valueOffset: K.WIDTH_VALUE, expected: cssPx(100), typeOffset: K.WIDTH_TYPE, typeValue: TYPE_POINTS_DIM },
  { prop: 'width', input: '100dip', valueOffset: K.WIDTH_VALUE, expected: cssPx(100) },
  { prop: 'width', input: { value: 100, unit: 'px' }, valueOffset: K.WIDTH_VALUE, expected: cssPx(100) },
  { prop: 'width', input: { value: 100, unit: 'dip' }, valueOffset: K.WIDTH_VALUE, expected: cssPx(100) },
  // The escape hatch: an explicit device pixel is NOT scaled.
  { prop: 'width', input: '100dppx', valueOffset: K.WIDTH_VALUE, expected: () => 100 },
  // Percentages are a [0,1] fraction and never scale.
  { prop: 'width', input: '50%', valueOffset: K.WIDTH_VALUE, expected: () => 0.5, typeOffset: K.WIDTH_TYPE, typeValue: TYPE_PERCENT_DIM },

  // --- the same contract across the other length-bearing properties ---------
  { prop: 'height', input: '100px', valueOffset: K.HEIGHT_VALUE, expected: cssPx(100) },
  { prop: 'minWidth', input: '100px', valueOffset: K.MIN_WIDTH_VALUE, expected: cssPx(100) },
  { prop: 'maxWidth', input: '100px', valueOffset: K.MAX_WIDTH_VALUE, expected: cssPx(100) },
  { prop: 'flexBasis', input: '100px', valueOffset: K.FLEX_BASIS_VALUE, expected: cssPx(100) },
  { prop: 'paddingLeft', input: '10px', valueOffset: K.PADDING_LEFT_VALUE, expected: cssPx(10), typeOffset: K.PADDING_LEFT_TYPE, typeValue: TYPE_POINTS_LP },
  { prop: 'marginTop', input: '10px', valueOffset: K.MARGIN_TOP_VALUE, expected: cssPx(10) },

  // --- plain lengths, cached across scales ----------------------------------
  { prop: 'paddingLeft', input: ' 10px ', valueOffset: K.PADDING_LEFT_VALUE, expected: cssPx(10) },
  { prop: 'paddingLeft', input: '10PX', valueOffset: K.PADDING_LEFT_VALUE, expected: cssPx(10) },
  { prop: 'paddingLeft', input: '.5px', valueOffset: K.PADDING_LEFT_VALUE, expected: cssPx(0.5) },
  { prop: 'paddingLeft', input: '25%', valueOffset: K.PADDING_LEFT_VALUE, expected: () => 0.25, typeOffset: K.PADDING_LEFT_TYPE, typeValue: 1 },
  { prop: 'marginTop', input: '-4px', valueOffset: K.MARGIN_TOP_VALUE, expected: cssPx(-4) },
  { prop: 'marginTop', input: '0', valueOffset: K.MARGIN_TOP_VALUE, expected: () => 0 },
  { prop: 'minWidth', input: '8dip', valueOffset: K.MIN_WIDTH_VALUE, expected: cssPx(8) },

  // --- shorthands go through their own parser -------------------------------
  { prop: 'padding', input: '10px 20px', valueOffset: K.PADDING_LEFT_VALUE, expected: cssPx(20) },
  { prop: 'padding', input: 10, valueOffset: K.PADDING_LEFT_VALUE, expected: cssPx(10) },
  { prop: 'margin', input: '10px', valueOffset: K.MARGIN_TOP_VALUE, expected: cssPx(10) },
  { prop: 'margin', input: 10, valueOffset: K.MARGIN_TOP_VALUE, expected: cssPx(10) },

  // --- gap: the longhands historically had no string case at all ------------
  { prop: 'gap', input: '10px', valueOffset: K.GAP_ROW_VALUE, expected: cssPx(10) },
  { prop: 'gap', input: '10px 20px', valueOffset: K.GAP_COLUMN_VALUE, expected: cssPx(20) },
  { prop: 'rowGap', input: '10px', valueOffset: K.GAP_ROW_VALUE, expected: cssPx(10) },
  { prop: 'rowGap', input: 10, valueOffset: K.GAP_ROW_VALUE, expected: cssPx(10) },
  { prop: 'columnGap', input: '10px', valueOffset: K.GAP_COLUMN_VALUE, expected: cssPx(10) },
  { prop: 'rowGap', input: { value: 10, unit: 'px' }, valueOffset: K.GAP_ROW_VALUE, expected: cssPx(10) },

  // --- border widths: also had no string case -------------------------------
  { prop: 'borderLeftWidth', input: '2px', valueOffset: K.BORDER_LEFT_VALUE, expected: cssPx(2) },
  { prop: 'borderLeftWidth', input: 2, valueOffset: K.BORDER_LEFT_VALUE, expected: cssPx(2) },
];

const TEXT_DIP: Case[] = [
  // FONT_SIZE's buffer is dip (TextEngine.kt applies COMPLEX_UNIT_SP), so these
  // must NOT scale — the mirror image of the geometry rows above.
  { prop: 'fontSize', input: 20, valueOffset: K.FONT_SIZE, expected: dipConstant(20) },
  { prop: 'fontSize', input: '20px', valueOffset: K.FONT_SIZE, expected: dipConstant(20) },
  { prop: 'fontSize', input: { value: 20, unit: 'px' }, valueOffset: K.FONT_SIZE, expected: dipConstant(20) },
  { prop: 'fontSize', input: { value: 20, unit: 'dip' }, valueOffset: K.FONT_SIZE, expected: dipConstant(20) },
  { prop: 'fontSize', input: '12.8px', valueOffset: K.FONT_SIZE, expected: dipConstant(12.8) },
  { prop: 'fontSize', input: '0.8rem', valueOffset: K.FONT_SIZE, expected: dipConstant(12.8) },
];

// An absolute line-height (TYPE 1) is CSS px: iOS reads points, Android's span applies the density.
const LINE_HEIGHT_DIP: Case[] = [
  { prop: 'lineHeight', input: 20, valueOffset: K.LINE_HEIGHT, expected: dipConstant(20), typeOffset: K.LINE_HEIGHT_TYPE, typeValue: 1 },
  { prop: 'lineHeight', input: '20px', valueOffset: K.LINE_HEIGHT, expected: dipConstant(20), typeOffset: K.LINE_HEIGHT_TYPE, typeValue: 1 },
  { prop: 'lineHeight', input: { value: 20, unit: 'dip' }, valueOffset: K.LINE_HEIGHT, expected: dipConstant(20), typeOffset: K.LINE_HEIGHT_TYPE, typeValue: 1 },
  { prop: 'lineHeight', input: '1.5', valueOffset: K.LINE_HEIGHT, expected: dipConstant(1.5), typeOffset: K.LINE_HEIGHT_TYPE, typeValue: 0 },
  { prop: 'lineHeight', input: '120%', valueOffset: K.LINE_HEIGHT, expected: dipConstant(1.2), typeOffset: K.LINE_HEIGHT_TYPE, typeValue: 0 },
  { prop: 'lineHeight', input: '500%', valueOffset: K.LINE_HEIGHT, expected: dipConstant(5), typeOffset: K.LINE_HEIGHT_TYPE, typeValue: 0 },
  { prop: 'lineHeight', input: '20', valueOffset: K.LINE_HEIGHT, expected: dipConstant(20), typeOffset: K.LINE_HEIGHT_TYPE, typeValue: 1 },
];

function assign(t: StyleUnderTest, prop: string, input: unknown) {
  (t.style as any)[prop] = input;
}

describe.each(SCALES)('screen scale %i', (scale) => {
  beforeEach(() => setScreenScale(scale));

  describe('geometry lengths are stored in device pixels', () => {
    it.each(GEOMETRY.map((c) => [`${c.prop} = ${JSON.stringify(c.input)}`, c] as const))('%s', (_label, c) => {
      const t = styleUnderTest();
      assign(t, c.prop, c.input);
      expect(t.getFloat32(c.valueOffset)).toBeCloseTo(c.expected(scale), 4);
      if (c.typeOffset !== undefined) {
        expect(t.getInt8(c.typeOffset)).toBe(c.typeValue);
      }
    });
  });

  describe('font metrics are stored in dip', () => {
    it.each(TEXT_DIP.map((c) => [`${c.prop} = ${JSON.stringify(c.input)}`, c] as const))('%s', (_label, c) => {
      const t = styleUnderTest();
      assign(t, c.prop, c.input);
      expect(t.getFloat32(c.valueOffset)).toBeCloseTo(c.expected(scale), 4);
    });
  });

  describe('absolute line-height is stored in dip', () => {
    it.each(LINE_HEIGHT_DIP.map((c) => [`${c.prop} = ${JSON.stringify(c.input)}`, c] as const))('%s', (_label, c) => {
      const t = styleUnderTest();
      assign(t, c.prop, c.input);
      expect(t.getFloat32(c.valueOffset)).toBeCloseTo(c.expected(scale), 4);
      expect(t.getInt8(c.typeOffset!)).toBe(c.typeValue);
    });
  });

  it('never writes NaN or Infinity, whatever the input', () => {
    const garbage = ['', 'bananas', 'NaNpx', '1e999px', 'calc(', '%', '-', 'auto auto auto auto auto', null, undefined, {}];
    for (const prop of ['width', 'height', 'minWidth', 'maxWidth', 'paddingLeft', 'marginTop', 'rowGap', 'flexBasis']) {
      for (const input of garbage) {
        const t = styleUnderTest();
        try {
          assign(t, prop, input);
        } catch {
          // A throw is a separate defect (the browser ignores a bad
          // declaration); this test only guards the buffer contents.
          continue;
        }
        const floats = new Float32Array(t.bytes.buffer);
        for (const [i, v] of floats.entries()) {
          expect(Number.isFinite(v), `${prop} = ${JSON.stringify(input)} wrote ${v} at f32 index ${i}`).toBe(true);
        }
      }
    }
  });
});

describe('scale invariance', () => {
  // A single assertion that catches the whole bug class: whatever spelling is
  // used, a CSS length must come out N times bigger at scale N.
  it.each(GEOMETRY.filter((c) => c.expected(1) !== 0 && c.expected(2) === c.expected(1) * 2).map((c) => [`${c.prop} = ${JSON.stringify(c.input)}`, c] as const))('%s scales linearly', (_label, c) => {
    const at = (scale: number) => {
      setScreenScale(scale);
      const t = styleUnderTest();
      assign(t, c.prop, c.input);
      return t.getFloat32(c.valueOffset);
    };
    const one = at(1);
    expect(one).not.toBe(0);
    expect(at(2)).toBeCloseTo(one * 2, 4);
    expect(at(3)).toBeCloseTo(one * 3, 4);
  });
});

describe('get/set round-trips in CSS pixels', () => {
  // The buffer stores device pixels, but the public unit is the CSS pixel in
  // both directions — otherwise reading a value and writing it back would
  // multiply it by the screen scale each time.
  const ROUND_TRIP: Array<[string, unknown, unknown]> = [
    ['width', '100px', { value: 100, unit: 'px' }],
    ['width', '50%', { value: 0.5, unit: '%' }],
    ['width', 'auto', 'auto'],
    ['height', '64px', { value: 64, unit: 'px' }],
    ['minWidth', '12px', { value: 12, unit: 'px' }],
    ['maxWidth', '480px', { value: 480, unit: 'px' }],
    ['paddingLeft', '8px', { value: 8, unit: 'px' }],
    ['marginTop', '24px', { value: 24, unit: 'px' }],
    ['left', '16px', { value: 16, unit: 'px' }],
  ];

  it.each(SCALES.flatMap((scale) => ROUND_TRIP.map(([prop, input, expected]) => [scale, prop, input, expected] as const)))('scale %i: %s = %j', (scale, prop, input, expected) => {
    setScreenScale(scale);
    const t = styleUnderTest();
    assign(t, prop, input);
    const read = (t.style as any)[prop];
    expect(read).toEqual(expected);

    // Writing the value straight back must not change it.
    const again = styleUnderTest();
    assign(again, prop, read);
    expect((again.style as any)[prop]).toEqual(expected);
  });
});

describe('CSS relative units', () => {
  // Before this, the native regex accepted only px|%|dip|em, so `rem` fell
  // through to parseFloat('1rem') === 1 and became 1 dip instead of 16 — the
  // reason @nativescript/tailwind has to pre-multiply rem by 16 before mason
  // ever sees it. Hand-written CSS got no such help.
  beforeEach(() => {
    setScreenScale(1);
    setCssUnitContext({ rootFontSize: 16, viewportWidth: 400, viewportHeight: 800 });
  });

  const CASES: Array<[string, number]> = [
    ['1rem', 16],
    ['0.5rem', 8],
    ['2rem', 32],
    ['12pt', 16], // 12pt = 12 * 96/72
    ['50vw', 200],
    ['25vh', 200],
    ['10vmin', 40], // min(400, 800) = 400
    ['10vmax', 80],
    ['10px', 10],
    ['10dip', 10],
    ['10', 10],
  ];

  it.each(CASES)('width: %s resolves to %i CSS px', (input, expected) => {
    const t = styleUnderTest();
    t.style.width = input as never;
    expect(t.getFloat32(K.WIDTH_VALUE)).toBeCloseTo(expected, 4);
  });

  it('scales relative units by the screen scale like any other length', () => {
    setScreenScale(3);
    const t = styleUnderTest();
    t.style.width = '1rem' as never;
    expect(t.getFloat32(K.WIDTH_VALUE)).toBeCloseTo(48, 4);
  });

  it('em on a length is relative to the element own font size', () => {
    const t = styleUnderTest();
    t.style.fontSize = 20;
    t.style.width = '2em' as never;
    expect(t.getFloat32(K.WIDTH_VALUE)).toBeCloseTo(40, 4);
  });

  it('em on a length falls back to the root font size when the element has none', () => {
    const t = styleUnderTest();
    t.style.width = '2em' as never;
    expect(t.getFloat32(K.WIDTH_VALUE)).toBeCloseTo(32, 4);
  });

  it('font-size in em becomes a percentage so inheritance resolves it natively', () => {
    const t = styleUnderTest();
    t.style.fontSize = '1.5em' as never;
    expect(t.getFloat32(K.FONT_SIZE)).toBe(150);
    expect(t.getInt8(K.FONT_SIZE_TYPE)).toBe(1);
  });

  it('font-size as a percentage or a bare number', () => {
    const t = styleUnderTest();
    t.style.fontSize = '50%' as never;
    expect(t.getFloat32(K.FONT_SIZE)).toBe(50);
    expect(t.getInt8(K.FONT_SIZE_TYPE)).toBe(1);
    t.style.fontSize = '18' as never;
    expect(t.getFloat32(K.FONT_SIZE)).toBe(18);
    expect(t.getInt8(K.FONT_SIZE_TYPE)).toBe(0);
  });

  it('font-size in rem is absolute against the root font size', () => {
    const t = styleUnderTest();
    t.style.fontSize = '1.5rem' as never;
    expect(t.getFloat32(K.FONT_SIZE)).toBe(24);
    expect(t.getInt8(K.FONT_SIZE_TYPE)).toBe(0);
  });

  it('an unknown viewport makes vw collapse to 0 rather than a bare number', () => {
    setCssUnitContext({ viewportWidth: 0, viewportHeight: 0 });
    const t = styleUnderTest();
    t.style.width = '50vw' as never;
    expect(t.getFloat32(K.WIDTH_VALUE)).toBe(0);
  });

  it('writes viewport units again against a new viewport, as a browser does on resize', () => {
    const t = styleUnderTest();
    t.style.width = '50vw' as never;
    t.style.height = '25vh' as never;
    setCssUnitContext({ viewportWidth: 1000, viewportHeight: 400 });
    refreshViewportUnits();
    expect(t.getFloat32(K.WIDTH_VALUE)).toBe(500);
    expect(t.getFloat32(K.HEIGHT_VALUE)).toBe(100);
  });

  it('forgets a viewport unit once the property is written without one', () => {
    const t = styleUnderTest();
    t.style.width = '50vw' as never;
    t.style.width = '10px' as never;
    setCssUnitContext({ viewportWidth: 1000, viewportHeight: 400 });
    refreshViewportUnits();
    expect(t.getFloat32(K.WIDTH_VALUE)).toBe(10);
  });

  it('forgets a viewport unit once the property is written as a number', () => {
    const t = styleUnderTest();
    t.style.width = '50vw' as never;
    t.style.width = 10 as never;
    setCssUnitContext({ viewportWidth: 1000, viewportHeight: 400 });
    refreshViewportUnits();
    expect(t.getFloat32(K.WIDTH_VALUE)).toBe(10);
  });

  it('tracks a style again when it uses a viewport unit after a refresh dropped it', () => {
    const t = styleUnderTest();
    t.style.width = '50vw' as never;
    t.style.width = '10px' as never;
    refreshViewportUnits();
    t.style.width = '50vw' as never;
    setCssUnitContext({ viewportWidth: 1000, viewportHeight: 400 });
    refreshViewportUnits();
    expect(t.getFloat32(K.WIDTH_VALUE)).toBe(500);
  });

  it('writes CSS text with a viewport unit again, for values the platform parses natively', () => {
    const t = styleUnderTest();
    t.style.background = 'linear-gradient(red 0 5vw, blue 0 10vw)';
    t.style.border = '1px solid red';
    const written: Record<string, unknown> = {};
    for (const name of ['background', 'border']) {
      Object.defineProperty(t.style, name, { configurable: true, set: (v: unknown) => (written[name] = v) });
    }
    refreshViewportUnits();
    expect(written).toEqual({ background: 'linear-gradient(red 0 5vw, blue 0 10vw)' });
  });
});

describe('Windows CSS-string shorthands', () => {
  // `__WINDOWS__` is compiled out here, so these call the handler setPseudoCssStringValue routes to.
  const apply = (t: StyleUnderTest, name: string, value: string) => (t.style as any).applyWindowsCssString(name, value);
  const sides = (t: StyleUnderTest, prefix: string) => ['TOP', 'RIGHT', 'BOTTOM', 'LEFT'].map((side) => t.getFloat32(K[`${prefix}_${side}_VALUE`]));

  beforeEach(() => {
    setScreenScale(1);
    setCssUnitContext({ rootFontSize: 16, viewportWidth: 400, viewportHeight: 800 });
  });

  // Box shorthands go to mason-core, which parses them straight into the buffer (tested in Rust).
  function withApplyStyle(result: boolean) {
    const calls: unknown[][] = [];
    (globalThis as any).NativeScript = { Mason: { Css: { ApplyStyle: (...args: unknown[]) => (calls.push(args), result) } } };
    return calls;
  }

  afterEach(() => {
    delete (globalThis as any).NativeScript;
  });

  it('hands box shorthands to mason-core with their property code', () => {
    const calls = withApplyStyle(true);
    const t = styleUnderTest();
    (t.style as any).nativeView = {};
    apply(t, 'padding', '1px 2px');
    expect(calls[0].slice(1, 3)).toEqual([StyleWriteProperty.Padding, '1px 2px']);
    // WinRT rejects undefined for a float, so every basis is a number.
    expect(calls[0].slice(3).map((v) => typeof v)).toEqual(['number', 'number']);
    expect(t.dirty() & PADDING_BIT).toBe(PADDING_BIT);
    apply(t, 'corner-shape-bottom-left', 'notch');
    expect(calls[1][1]).toBe(StyleWriteProperty.CornerShapeBottomLeft);
    expect(t.dirty() & BORDER_RADIUS_BIT).toBe(BORDER_RADIUS_BIT);
  });

  it('applies an inline style attribute through mason-core and returns the rest', () => {
    const calls: unknown[][] = [];
    (globalThis as any).NativeScript = { Mason: { Css: { ApplyDeclarations: (...args: unknown[]) => (calls.push(args), `${PADDING_BIT},0,0,0\u001dbackground-color\u001fred\u001efont-family\u001fserif`) } } };
    const t = styleUnderTest();
    (t.style as any).nativeView = {};
    expect((t.style as any).applyInlineDeclarations('padding: 4px; background-color: red; font-family: serif')).toEqual([
      ['background-color', 'red'],
      ['font-family', 'serif'],
    ]);
    expect(calls[0].slice(1).map((v) => typeof v)).toEqual(['string', 'number', 'number']);
    expect(t.dirty() & PADDING_BIT).toBe(PADDING_BIT);
    (globalThis as any).NativeScript.Mason.Css.ApplyDeclarations = () => '';
    expect((t.style as any).applyInlineDeclarations('color: red')).toBeNull();
  });

  it('resolves calc() first, since mason-core reads none', () => {
    const calls = withApplyStyle(true);
    const t = styleUnderTest();
    (t.style as any).nativeView = {};
    apply(t, 'margin', 'calc(1px + 2px) 4px');
    expect(calls[0][2]).toBe('3px 4px');
  });

  it('commits nothing when mason-core rejects the value', () => {
    withApplyStyle(false);
    const t = styleUnderTest();
    (t.style as any).nativeView = {};
    apply(t, 'border', '1px 2px');
    expect(t.dirty()).toBe(-1n);
  });

  it('routes text-decoration and the border side lists to mason-core', () => {
    const calls = withApplyStyle(true);
    const t = styleUnderTest();
    (t.style as any).nativeView = {};
    apply(t, 'text-decoration', 'underline red');
    expect(calls[0][1]).toBe(StyleWriteProperty.TextDecoration);
    for (const bit of [51n, 52n, 62n, 67n]) expect(t.dirty() & (1n << bit)).toBe(1n << bit);
    apply(t, 'text-decoration-line', 'none');
    expect(calls[1][1]).toBe(StyleWriteProperty.TextDecorationLine);
    apply(t, 'border-color', 'red blue');
    expect(calls[2][1]).toBe(StyleWriteProperty.BorderColor);
    apply(t, 'border-width', 'thin');
    expect(calls[3][1]).toBe(StyleWriteProperty.BorderWidth);
  });

  it.each([
    ['transform-origin', StyleWriteProperty.TransformOrigin, 81n],
    ['object-position', StyleWriteProperty.ObjectPosition, 72n],
    ['text-indent', StyleWriteProperty.TextIndent, 79n],
    ['word-spacing', StyleWriteProperty.WordSpacing, 77n],
    ['font-stretch', StyleWriteProperty.FontStretch, 78n],
    ['font-variant-numeric', StyleWriteProperty.FontVariantNumeric, 71n],
    ['fit-tolerance', StyleWriteProperty.FitTolerance, 87n],
    ['outline', StyleWriteProperty.Outline, 89n],
    ['outline-width', StyleWriteProperty.OutlineWidth, 89n],
    ['outline-offset', StyleWriteProperty.OutlineOffset, 89n],
  ])('routes %s to mason-core', (name, code, state) => {
    const calls = withApplyStyle(true);
    const t = styleUnderTest();
    (t.style as any).nativeView = {};
    apply(t, name, '1px');
    expect(calls[0][1]).toBe(code);
    expect(t.dirty() & (1n << state)).toBe(1n << state);
  });
});

describe('resetting a color', () => {
  // Core resets a property to undefined when its rule stops matching (`details[open] summary`,
  // leaving :active); the native side must see it unset, not keep the old value.
  it('unsets color, which then inherits', () => {
    const t = styleUnderTest();
    t.style.color = '#ff0000';
    expect(t.getInt8(K.FONT_COLOR_STATE)).toBe(1);
    (t.style as any).color = undefined;
    expect(t.getInt8(K.FONT_COLOR_STATE)).toBe(0);
  });

  it('writes the same background-color string on every element', () => {
    const a = styleUnderTest();
    const b = styleUnderTest();
    a.style.backgroundColor = '#3B5BDB';
    b.style.backgroundColor = '#3B5BDB';
    expect(a.getInt32(K.BACKGROUND_COLOR) >>> 0).toBe(0xff3b5bdb);
    expect(b.getInt32(K.BACKGROUND_COLOR) >>> 0).toBe(0xff3b5bdb);
  });

  it('unsets background-color, which goes transparent', () => {
    const t = styleUnderTest();
    t.style.backgroundColor = '#ff0000';
    expect(t.getInt8(K.BACKGROUND_COLOR_STATE)).toBe(1);
    (t.style as any).backgroundColor = undefined;
    expect(t.getInt8(K.BACKGROUND_COLOR_STATE)).toBe(0);
    expect(t.getInt32(K.BACKGROUND_COLOR)).toBe(0);
  });
});

describe('text-decoration serializing', () => {
  it('names the line bit set', () => {
    expect(textDecorationLineToCss(16)).toBe('grammar-error');
    expect(textDecorationLineToCss(5)).toBe('underline line-through');
    expect(textDecorationLineToCss(0)).toBe('none');
  });
});

describe('text-orientation', () => {
  it.each([
    ['mixed', 0, 'mixed'],
    ['upright', 1, 'upright'],
    ['sideways', 2, 'sideways'],
    ['sideways-right', 2, 'sideways'],
  ])('%s is stored as %i and reads back as %s', (input, stored, read) => {
    const t = styleUnderTest();
    assign(t, 'text-orientation', input);
    expect(t.getUint8(K.TEXT_ORIENTATION)).toBe(stored);
    expect(t.getUint8(K.TEXT_ORIENTATION_STATE)).toBe(1);
    expect((t.style as any).textOrientation).toBe(read);
  });

  it('an unknown keyword leaves it inherited', () => {
    const t = styleUnderTest();
    assign(t, 'textOrientation', 'diagonal');
    expect(t.getUint8(K.TEXT_ORIENTATION_STATE)).toBe(0);
    expect((t.style as any).textOrientation).toBe('mixed');
  });
});

describe('text-combine-upright', () => {
  it.each([
    ['none', 0, 'none'],
    ['all', 1, 'all'],
    ['digits', 2, 'digits 2'],
    ['digits 4', 4, 'digits 4'],
  ])('%s is stored as %i and reads back as %s', (input, stored, read) => {
    const t = styleUnderTest();
    assign(t, 'text-combine-upright', input);
    expect(t.getUint8(K.TEXT_COMBINE_UPRIGHT)).toBe(stored);
    expect(t.getUint8(K.TEXT_COMBINE_UPRIGHT_STATE)).toBe(1);
    expect((t.style as any).textCombineUpright).toBe(read);
  });

  it.each(['digits 5', 'digits 1', 'all digits', 'horizontal'])('%s leaves it inherited', (input) => {
    const t = styleUnderTest();
    assign(t, 'textCombineUpright', input);
    expect(t.getUint8(K.TEXT_COMBINE_UPRIGHT_STATE)).toBe(0);
  });
});

describe('text-spacing-trim', () => {
  it.each([
    ['normal', 0],
    ['space-all', 1],
    ['space-first', 2],
    ['trim-start', 3],
    ['trim-both', 4],
    ['trim-all', 5],
    ['auto', 6],
  ])('%s is stored as %i', (input, stored) => {
    const t = styleUnderTest();
    assign(t, 'text-spacing-trim', input);
    expect(t.getUint8(K.TEXT_SPACING_TRIM)).toBe(stored);
    expect(t.getUint8(K.TEXT_SPACING_TRIM_STATE)).toBe(1);
    expect((t.style as any).textSpacingTrim).toBe(input);
  });

  it('an unknown keyword leaves it inherited', () => {
    const t = styleUnderTest();
    assign(t, 'textSpacingTrim', 'trim-end');
    expect(t.getUint8(K.TEXT_SPACING_TRIM_STATE)).toBe(0);
    expect((t.style as any).textSpacingTrim).toBe('normal');
  });
});

describe('text-indent', () => {
  // mason-core parses it (tested in Rust); a length is stored in device px.
  it.each(SCALES)('reads a length back in CSS pixels at scale %i', (scale) => {
    setScreenScale(scale);
    const t = styleUnderTest();
    t.view.setUint8(K.TEXT_INDENT_STATE, 1);
    t.view.setFloat32(K.TEXT_INDENT, 10 * scale, true);
    expect((t.style as any).textIndent).toBe('10px');
    t.view.setUint8(K.TEXT_INDENT_TYPE, 1);
    t.view.setFloat32(K.TEXT_INDENT, 5, true);
    expect((t.style as any).textIndent).toBe('5%');
  });

  it('sends a number as CSS pixels', () => {
    const t = styleUnderTest();
    const calls: unknown[][] = [];
    (t.style as any).applyStyleWrite = (...args: unknown[]) => calls.push(args);
    assign(t, 'textIndent', 12);
    expect(calls).toEqual([['text-indent', StyleWriteProperty.TextIndent, 12]]);
  });
});

describe('line-clamp', () => {
  it.each([
    ['lineClamp', 3, 3],
    ['lineClamp', '2', 2],
    ['line-clamp', 'none', 0],
    ['-webkit-line-clamp', '4', 4],
  ])('%s = %j', (prop, input, lines) => {
    const t = styleUnderTest();
    assign(t, prop, input);
    expect(t.getInt32(K.LINE_CLAMP)).toBe(lines);
    expect(t.getUint8(K.LINE_CLAMP_STATE)).toBe(1);
    expect((t.style as any).lineClamp).toBe(lines || 'none');
  });

  it.each(['-1', 'bananas'])('ignores %s', (input) => {
    const t = styleUnderTest();
    assign(t, 'lineClamp', input);
    expect(t.getUint8(K.LINE_CLAMP_STATE)).toBe(0);
  });
});

describe('transform-origin and object-position', () => {
  beforeEach(() => setScreenScale(2));

  // mason-core parses both (tested in Rust); lengths are stored in device px.
  it('read back in CSS pixels', () => {
    const t = styleUnderTest();
    t.view.setUint8(K.TRANSFORM_ORIGIN_STATE, 1);
    t.view.setUint8(K.TRANSFORM_ORIGIN_X_TYPE, 0);
    t.view.setFloat32(K.TRANSFORM_ORIGIN_X_VALUE, 20, true);
    t.view.setUint8(K.TRANSFORM_ORIGIN_Y_TYPE, 1);
    t.view.setFloat32(K.TRANSFORM_ORIGIN_Y_VALUE, 20, true);
    expect((t.style as any).transformOrigin).toBe('10px 20%');
    expect((t.style as any).objectPosition).toBe('50% 50%');
    t.view.setUint8(K.OBJECT_POSITION_STATE, 1);
    t.view.setUint8(K.OBJECT_POSITION_X_TYPE, 1);
    t.view.setFloat32(K.OBJECT_POSITION_X_VALUE, 100, true);
    t.view.setUint8(K.OBJECT_POSITION_Y_TYPE, 0);
    t.view.setFloat32(K.OBJECT_POSITION_Y_VALUE, 8, true);
    expect((t.style as any).objectPosition).toBe('100% 4px');
  });
});

describe('em resolves against the font size CSS would compute', () => {
  // A Style linked to a view whose ancestors' Styles are given, nearest first.
  function linked(...ancestors: (StyleUnderTest | null)[]) {
    const t = styleUnderTest();
    let parent: any = undefined;
    for (const ancestor of [...ancestors].reverse()) {
      parent = { parent, [style_]: ancestor?.style };
    }
    (t.style as any).view_ = { parent };
    return t;
  }

  beforeEach(() => {
    setScreenScale(1);
    setCssUnitContext({ rootFontSize: 16, viewportWidth: 400, viewportHeight: 800 });
  });

  it('an em font size is a share of the parent font size, not that many px', () => {
    const parent = styleUnderTest();
    parent.style.fontSize = 20 as never;
    const badge = linked(parent);
    badge.style.fontSize = '0.75em' as never;
    (badge.style as any).paddingLeft = '0.65em';
    expect(badge.getFloat32(K.PADDING_LEFT_VALUE)).toBeCloseTo(0.65 * 15, 3);
  });

  it('a percentage font size, through several ancestors', () => {
    const root = styleUnderTest();
    root.style.fontSize = '2rem' as never;
    const middle = linked(root);
    middle.style.fontSize = '50%' as never;
    const leaf = linked(middle, root);
    leaf.style.fontSize = '1.5em' as never;
    (leaf.style as any).paddingTop = '1em';
    expect(leaf.getFloat32(K.PADDING_TOP_VALUE)).toBeCloseTo(24, 3);
  });

  it('with no font size of its own, the element inherits one', () => {
    const parent = styleUnderTest();
    parent.style.fontSize = 24 as never;
    const child = linked(null, parent);
    (child.style as any).marginTop = '1em';
    expect(child.getFloat32(K.MARGIN_TOP_VALUE)).toBeCloseTo(24, 3);
  });

  it('with no ancestor font size, the root font size', () => {
    const lone = styleUnderTest();
    lone.style.fontSize = '50%' as never;
    (lone.style as any).paddingLeft = '1em';
    expect(lone.getFloat32(K.PADDING_LEFT_VALUE)).toBeCloseTo(8, 3);
  });

  it('an absolute font size is used as is', () => {
    const parent = styleUnderTest();
    parent.style.fontSize = 40 as never;
    const child = linked(parent);
    child.style.fontSize = 10 as never;
    (child.style as any).paddingLeft = '2em';
    expect(child.getFloat32(K.PADDING_LEFT_VALUE)).toBeCloseTo(20, 3);
  });
});

describe('flex-wrap', () => {
  it('accepts the CSS spelling nowrap, so it can undo wrap', () => {
    const t = styleUnderTest();
    t.style.flexWrap = 'wrap';
    expect(t.getInt8(K.FLEX_WRAP)).toBe(1);
    t.style.flexWrap = 'nowrap';
    expect(t.getInt8(K.FLEX_WRAP)).toBe(0);
    expect(t.style.flexWrap).toBe('nowrap');
  });
});

describe('text-align', () => {
  it('writes one byte, leaving text-justify alone', () => {
    const t = styleUnderTest();
    (t.style as any).textJustify = 'inter-character';
    const justify = t.getInt8(K.TEXT_JUSTIFY);
    const justifyState = t.getInt8(K.TEXT_JUSTIFY_STATE);
    (t.style as any).textAlignment = 'center';
    expect(t.getInt8(K.TEXT_JUSTIFY)).toBe(justify);
    expect(t.getInt8(K.TEXT_JUSTIFY_STATE)).toBe(justifyState);
    expect(t.getInt8(K.TEXT_ALIGN_STATE)).toBe(1);
    expect((t.style as any).textAlignment).toBe('center');
  });
});

describe('a style object with text-justify then text-align', () => {
  it('keeps text-justify, whichever lands first', () => {
    const t = styleUnderTest();
    (t.style as any).textJustify = 'inter-character';
    (t.style as any).textAlignment = 'justify';
    expect((t.style as any).textJustify).toBe('inter-character');
    expect((t.style as any).textAlignment).toBe('justify');
  });
});
