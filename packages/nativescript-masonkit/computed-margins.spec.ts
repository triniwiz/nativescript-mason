import { describe, expect, it } from 'vitest';
import { ViewBase } from './common';
import { native_ } from './symbols';

function view(native: any) {
  const v = Object.create(ViewBase.prototype) as any;
  v[native_] = native;
  return v;
}

const sides = (v: any) => [v.effectiveMarginTop, v.effectiveMarginRight, v.effectiveMarginBottom, v.effectiveMarginLeft];

describe('effectiveMargin on a mason view', () => {
  const native = { node: { computedLayout: { marginTop: 1, marginRight: 2, marginBottom: 3, marginLeft: 4 } } };

  it("reports the margins of mason's last layout", () => {
    expect(sides(view(native))).toEqual([1, 2, 3, 4]);
  });

  it('keeps a value core set', () => {
    const v = view(native);
    v.effectiveMarginLeft = 9;
    v.effectiveMarginTop = 0;
    expect(sides(v)).toEqual([0, 2, 3, 9]);
  });

  it('is 0 before there is a native view', () => {
    expect(sides(view(undefined))).toEqual([0, 0, 0, 0]);
  });
});
