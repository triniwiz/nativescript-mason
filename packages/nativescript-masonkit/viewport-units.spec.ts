import { beforeEach, describe, expect, it } from 'vitest';
import { setScreenScale } from '../../tools/testing/mason-test-kit/ns-layout';
import { styleKey } from '../../tools/testing/mason-test-kit/style-keys';
import { masonHost } from '../../tools/testing/mason-test-kit/style-hosts';
import { setCssUnitContext } from './units';
import { beginStyleWrite, cssLengthToDip, endStyleWrite, isSideList, refreshViewportUnits, resolveGridTrackUnits } from './style';
import './properties';

describe('dynamic/small/large viewport units (dvh, svh, lvh, dvw, svw, lvw, dvmin/max, svmin/max, lvmin/max)', () => {
  beforeEach(() => {
    setScreenScale(2);
    setCssUnitContext({ rootFontSize: 16, viewportWidth: 400, viewportHeight: 800 });
  });

  it('resolves standalone and math-function viewport lengths in cssLengthToDip', () => {
    expect(cssLengthToDip('100dvh')).toBe(800);
    expect(cssLengthToDip('50svw')).toBe(200);
    expect(cssLengthToDip('25lvh')).toBe(200);
    expect(cssLengthToDip('10dvmin')).toBe(40);
    expect(cssLengthToDip('10lvmax')).toBe(80);
    expect(cssLengthToDip('calc(100dvh - 40px)')).toBe(760);
    expect(cssLengthToDip('min(85dvh, 600px)')).toBe(600);
    expect(cssLengthToDip('clamp(10svh, 50dvw, 30lvh)')).toBe(200);
  });

  it('expands dynamic/small/large viewport units in grid track lists', () => {
    expect(resolveGridTrackUnits('100dvh 50dvw')).toBe('800px 200px');
    expect(resolveGridTrackUnits('minmax(10svh, 25lvw)')).toBe('minmax(80px, 100px)');
  });

  it('accepts dynamic/small/large viewport units in shorthand side lists', () => {
    expect(isSideList('5dvh 2dvw')).toBe(true);
    expect(isSideList('10svh 4lvw 5dvmin 2lvmax')).toBe(true);
  });

  it('resolves dynamic/small/large viewport units through gap, inset, and size CSS properties', () => {
    const { under, style } = masonHost();
    (style as any)['row-gap'] = '10dvh';
    (style as any)['column-gap'] = '5svw';
    (style as any)['top'] = '5svh';
    (style as any)['left'] = '10lvw';
    (style as any)['max-height'] = '85dvh';

    expect(under.getFloat32(styleKey('GAP_ROW_VALUE'))).toBeCloseTo(80 * 2, 3);
    expect(under.getFloat32(styleKey('GAP_COLUMN_VALUE'))).toBeCloseTo(20 * 2, 3);
    expect(under.getFloat32(styleKey('INSET_TOP_VALUE'))).toBeCloseTo(40 * 2, 3);
    expect(under.getFloat32(styleKey('INSET_LEFT_VALUE'))).toBeCloseTo(40 * 2, 3);
    expect(under.getFloat32(styleKey('MAX_HEIGHT_VALUE'))).toBeCloseTo(680 * 2, 3);
  });

  it('tracks dvh/svh/lvh/dvw style writes for refreshViewportUnits()', () => {
    let reapplied = 0;
    const target: Record<string, unknown> = {
      set customProp(_v: unknown) {
        reapplied++;
      },
    };

    beginStyleWrite(target, 'customProp', '85dvh');
    endStyleWrite();
    refreshViewportUnits();
    expect(reapplied).toBe(1);
  });
});
