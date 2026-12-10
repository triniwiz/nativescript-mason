import { describe, expect, it, vi } from 'vitest';
import { ListBase, scrollRowIntoView } from './common';

function list() {
  const l = Object.create(ListBase.prototype) as any;
  l._defaultTemplate = { key: 'default', createView: () => null };
  l._itemTemplatesInternal = [l._defaultTemplate];
  l.refresh = vi.fn();
  l._registerItemTemplates = vi.fn();
  return l;
}

const tpl = (key: string) => ({ key, createView: () => ({ key }) as any });

describe('Ul keyed templates', () => {
  it('keeps the default template first and appends the keyed ones', () => {
    const l = list();
    l._onItemTemplatesChanged([tpl('a'), tpl('b')]);
    expect(l._itemTemplatesInternal.map((t: any) => t.key)).toEqual(['default', 'a', 'b']);
    expect(l._registerItemTemplates).toHaveBeenCalledOnce();
    expect(l.refresh).toHaveBeenCalledOnce();
  });

  it('lets the selector pick a keyed template', () => {
    const l = list();
    l._onItemTemplatesChanged([tpl('a'), tpl('b')]);
    const items = [{ type: 'b' }, { type: 'a' }];
    l._getDataItem = (i: number) => items[i];
    l.itemTemplateSelector = (item: any) => item.type;
    expect(l._getItemTemplate(0).key).toBe('b');
    expect(l._getItemTemplate(1).key).toBe('a');
  });

  it('resets to the default template alone when templates are cleared', () => {
    const l = list();
    l._onItemTemplatesChanged([tpl('a')]);
    l._onItemTemplatesChanged(null);
    expect(l._itemTemplatesInternal.map((t: any) => t.key)).toEqual(['default']);
  });
});

describe('Ul scrolling', () => {
  it('routes both scroll methods to the platform scroll with the animated flag', () => {
    const l = list();
    l._scrollToIndex = vi.fn();
    l.scrollToIndex(5);
    l.scrollToIndexAnimated(9);
    expect(l._scrollToIndex.mock.calls).toEqual([
      [5, false],
      [9, true],
    ]);
  });
});

describe('scrollRowIntoView (Windows, Linux)', () => {
  const row = () => ({ scrollIntoView: vi.fn() });

  it('scrolls the row at the index to the start', () => {
    const rows = [row(), row(), row()];
    scrollRowIntoView(rows, 1, false);
    scrollRowIntoView(rows, 2, true);
    expect(rows[1].scrollIntoView).toHaveBeenCalledWith({ block: 'start', behavior: 'auto' });
    expect(rows[2].scrollIntoView).toHaveBeenCalledWith({ block: 'start', behavior: 'smooth' });
    expect(rows[0].scrollIntoView).not.toHaveBeenCalled();
  });

  it('ignores an index without a scrollable row', () => {
    expect(() => {
      scrollRowIntoView([undefined, {}], 0, false);
      scrollRowIntoView([undefined, {}], 1, false);
      scrollRowIntoView([], 5, false);
    }).not.toThrow();
  });
});
