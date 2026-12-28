import { beforeAll, describe, expect, it, vi } from 'vitest';
import { styleUnderTest } from '../../tools/testing/mason-test-kit/style-under-test';
import { styleKey } from '../../tools/testing/mason-test-kit/style-keys';
import { setScreenScale } from '../../tools/testing/mason-test-kit/ns-layout';
import { StyleWriteProperty } from './style-write-property';
import { style_ } from './symbols';
import { ViewBase } from './common';
import { Caption, Col, Colgroup, Table, Tbody, Td, Tfoot, Th, Thead, Tr } from './web';

const weakRef = WeakRef.prototype as any;
weakRef.get ??= function (this: WeakRef<object>) {
  return this.deref();
};

beforeAll(() => {
  vi.spyOn(ViewBase, 'preflight', 'get').mockReturnValue(false);
});

const TABLE_PARTS: Array<[new () => any, string]> = [
  [Table, 'table'],
  [Caption, 'table-caption'],
  [Thead, 'table-header-group'],
  [Tbody, 'table-row-group'],
  [Tfoot, 'table-footer-group'],
  [Tr, 'table-row'],
  [Td, 'table-cell'],
  [Th, 'table-cell'],
  [Col, 'table-column'],
  [Colgroup, 'table-column-group'],
];

for (const [element] of TABLE_PARTS) {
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
    expect(TABLE_PARTS.map(([Part]) => new Part().style.display)).toEqual(TABLE_PARTS.map(([, display]) => display));
    expect(byte(new Table(), 'TABLE_FLAGS')).toBe(8);
  });

  it('span columns and rows', () => {
    const cell = new Td() as any;
    cell.colSpan = '3';
    cell.rowSpan = 2;
    expect([byte(cell, 'COL_SPAN'), byte(cell, 'ROW_SPAN')]).toEqual([3, 2]);
    cell.rowSpan = '0';
    expect(byte(cell, 'ROW_SPAN')).toBe(255);
    cell.rowSpan = -1;
    expect(byte(cell, 'ROW_SPAN')).toBe(1);
    cell.rowSpan = 5000;
    expect(byte(cell, 'ROW_SPAN')).toBe(254);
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

  it('starts from initial values and forwards setters to style_write', () => {
    const t = styleUnderTest();
    const style = t.style as any;
    const write = (style.applyStyleWrite = vi.fn());
    expect([style.borderCollapse, style.captionSide, style.tableLayout, style.borderSpacing]).toEqual(['separate', 'top', 'auto', '0px']);
    style.borderCollapse = 'collapse';
    style.captionSide = 'bottom';
    style.tableLayout = 'fixed';
    style.borderSpacing = '4px 8px';
    expect(write.mock.calls.map(([, prop, value]) => [prop, value])).toEqual([
      [StyleWriteProperty.BorderCollapse, 'collapse'],
      [StyleWriteProperty.CaptionSide, 'bottom'],
      [StyleWriteProperty.TableLayout, 'fixed'],
      [StyleWriteProperty.BorderSpacing, '4px 8px'],
    ]);
    t.view.setUint8(styleKey('TABLE_FLAGS'), 1 | 2 | 4);
    expect([style.borderCollapse, style.captionSide, style.tableLayout]).toEqual(['collapse', 'bottom', 'fixed']);
  });

  it('reads border-spacing across screen scales', () => {
    for (const scale of [1, 2, 3]) {
      setScreenScale(scale);
      const t = styleUnderTest();
      const style = t.style as any;
      t.view.setFloat32(styleKey('BORDER_SPACING_X'), 4 * scale, true);
      t.view.setFloat32(styleKey('BORDER_SPACING_Y'), 8 * scale, true);
      expect(style.borderSpacing).toBe('4px 8px');
      t.view.setFloat32(styleKey('BORDER_SPACING_Y'), 4 * scale, true);
      expect(style.borderSpacing).toBe('4px');
    }
  });
});
