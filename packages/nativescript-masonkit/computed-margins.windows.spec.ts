import { describe, expect, it, vi } from 'vitest';

vi.mock('./winui', () => ({ Xaml: {}, XAML_NS: 'Microsoft.UI.Xaml' }));

import { Utils } from '@nativescript/core';
import { ViewBase } from './common';
import { native_ } from './symbols';

describe('effectiveMargin on a windows mason view', () => {
  it("reads the node's shallow layout, converting its DIPs to device px", () => {
    const v = Object.create(ViewBase.prototype) as any;
    v[native_] = { Node: { GetShallowLayout: () => ({ MarginTop: 1, MarginRight: 2, MarginBottom: 3, MarginLeft: 4 }) } };
    expect([v.effectiveMarginTop, v.effectiveMarginRight, v.effectiveMarginBottom, v.effectiveMarginLeft]).toEqual([1, 2, 3, 4].map((v) => Utils.layout.toDevicePixels(v)));
  });
});
