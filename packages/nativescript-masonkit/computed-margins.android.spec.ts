import { describe, expect, it } from 'vitest';
import { ViewBase } from './common';
import { native_ } from './symbols';

describe('effectiveMargin on an android mason view', () => {
  it("reads the node's computed margins", () => {
    const v = Object.create(ViewBase.prototype) as any;
    v[native_] = { getNode: () => ({ getComputedMarginTop: () => 1, getComputedMarginRight: () => 2, getComputedMarginBottom: () => 3, getComputedMarginLeft: () => 4 }) };
    expect([v.effectiveMarginTop, v.effectiveMarginRight, v.effectiveMarginBottom, v.effectiveMarginLeft]).toEqual([1, 2, 3, 4]);
  });
});
