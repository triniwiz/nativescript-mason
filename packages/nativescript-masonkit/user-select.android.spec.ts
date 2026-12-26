import { describe, expect, it, vi } from 'vitest';
import { ViewBase } from './common';
import { parseUserSelect } from './properties';
import { getSelection } from './selection';
import { native_, pointerEvents_, touchAction_, userSelect_ } from './symbols';

const TextSelection = { text: vi.fn(() => 'some text'), rects: vi.fn(() => '10 20 30 5 0 25 50 5'), select: vi.fn() };
(globalThis as any).org = { nativescript: { mason: { masonkit: { TextSelection } } } };

describe('user-select', () => {
  it.each([
    ['auto', 0],
    ['none', 1],
    [' Text ', 2],
    ['all', 3],
    ['contain', 2],
    ['bogus', 0],
  ])('reads %s', (value, expected) => expect(parseUserSelect(value)).toBe(expected));

  it('reaches the node of views that have it as a getter only', () => {
    const node = { userSelect: 0, pointerEvents: 0, touchAction: 0 };
    const view = new ViewBase() as any;
    view[native_] = { getNode: () => node };
    Object.assign(view, { [userSelect_]: 1, [pointerEvents_]: 1, [touchAction_]: 2 });
    view._applyUserSelect();
    view._applyPointerEvents();
    view._applyTouchAction();
    expect(node).toEqual({ userSelect: 1, pointerEvents: 1, touchAction: 2 });
  });

  it('gives the selection as a range', () => {
    const selection = getSelection();
    expect([selection.type, selection.rangeCount, `${selection}`]).toEqual(['Range', 1, 'some text']);
    expect(selection.getRangeAt(0).getBoundingClientRect().toJSON()).toMatchObject({ left: 0, top: 20, width: 50, height: 10 });
    expect(() => selection.getRangeAt(1)).toThrow(RangeError);
    const native = {};
    selection.selectAllChildren({ [native_]: native });
    expect(TextSelection.select).toHaveBeenLastCalledWith(native);
    selection.removeAllRanges();
    expect(TextSelection.select).toHaveBeenLastCalledWith(null);
  });
});
