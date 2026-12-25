import { beforeAll, describe, expect, it, vi } from 'vitest';
import { styleUnderTest } from '../../tools/testing/mason-test-kit/style-under-test';
import { styleKey } from '../../tools/testing/mason-test-kit/style-keys';
import { style_ } from './symbols';
import { ViewBase } from './common';
import { Col, Table, Td, Th, Tr } from './web';

const weakRef = WeakRef.prototype as any;
weakRef.get ??= function (this: WeakRef<object>) {
  return this.deref();
};

beforeAll(() => {
  vi.spyOn(ViewBase, 'preflight', 'get').mockReturnValue(false);
});

for (const element of [Table, Tr, Td, Th, Col] as any[]) {
  Object.defineProperty(element.prototype, '_styleHelper', {
    get(this: any) {
      if (!this[style_]) {
        const under = styleUnderTest();
        (under.style as any).view_ = this;
        this[style_] = under.style;
      }
      return this[style_];
    },
  });
}

const byte = (view: any, key: string) => view._styleHelper.style_view.getUint8(styleKey(key));

describe('table elements', () => {
  it('take their part of the table', () => {
    expect([Table, Tr, Td, Th, Col].map((Part: any) => new Part().style.display)).toEqual(['table', 'table-row', 'table-cell', 'table-cell', 'table-column']);
    expect(byte(new Table(), 'TABLE_FLAGS')).toBe(8);
  });

  it('span columns and rows', () => {
    const cell = new Td() as any;
    cell.colSpan = '3';
    cell.rowSpan = 2;
    expect([byte(cell, 'COL_SPAN'), byte(cell, 'ROW_SPAN')]).toEqual([3, 2]);
    cell.rowSpan = '0';
    expect(byte(cell, 'ROW_SPAN')).toBe(255);
    cell.colSpan = '-4';
    expect([cell.colSpan, byte(cell, 'COL_SPAN')]).toEqual([1, 1]);
    cell.colSpan = 5000;
    expect(byte(cell, 'COL_SPAN')).toBe(254);
    const col = new Col() as any;
    col.span = '2';
    expect(byte(col, 'COL_SPAN')).toBe(2);
  });
});

describe('table styles', () => {
  it('display keeps a part of a table apart from a block', () => {
    const { style } = styleUnderTest();
    for (const value of ['table', 'inline-table', 'table-row-group', 'table-header-group', 'table-footer-group', 'table-row', 'table-cell', 'table-caption', 'table-column', 'table-column-group', 'block', 'flex']) {
      style.display = value as any;
      expect(style.display).toBe(value);
    }
  });

  it('starts from the initial values', () => {
    const style = styleUnderTest().style as any;
    expect([style.borderCollapse, style.captionSide, style.tableLayout, style.borderSpacing]).toEqual(['separate', 'top', 'auto', '0px']);
  });
});
