import { describe, expect, it, vi } from 'vitest';
import { CompositionEvent } from './common';
import { native_ } from './symbols';
import { Input } from './input';
import { TextArea } from './textarea';

/** A field that keeps its text and selection as the native ones do. */
function nativeField(text = '') {
  const field = {
    text,
    range: [text.length, text.length],
    getValue: () => field.text,
    setValue: vi.fn((value: string) => {
      field.text = value;
      field.range = [value.length, value.length];
    }),
    getSelectionStart: () => field.range[0],
    getSelectionEnd: () => field.range[1],
    setSelection: vi.fn((start: number, end: number) => {
      if (start < 0 || end > field.text.length) throw new Error('out of bounds');
      field.range = [start, end];
    }),
  };
  return field;
}

function shown(Element: any, text: string, type?: string) {
  const el = new Element() as any;
  if (type) el.type = type;
  const native = nativeField(text);
  el[native_] = native;
  return { el, native };
}

const range = (el: any) => [el.selectionStart, el.selectionEnd];

describe.each([
  ['input', Input],
  ['textarea', TextArea],
])('the selection of an <%s>', (_name, Element) => {
  it('is read from the native field', () => {
    const { el, native } = shown(Element, 'hello');
    expect(range(el)).toEqual([5, 5]);
    native.range = [4, 1];
    expect(range(el)).toEqual([1, 4]);
  });

  it('is set within the text, start first', () => {
    const { el } = shown(Element, 'hello');
    el.setSelectionRange(1, 3);
    expect(range(el)).toEqual([1, 3]);
    el.setSelectionRange(2, 99);
    expect(range(el)).toEqual([2, 5]);
    el.setSelectionRange(4, 2);
    expect(range(el)).toEqual([2, 2]);
    el.setSelectionRange(null, null);
    expect(range(el)).toEqual([0, 0]);
    el.select();
    expect(range(el)).toEqual([0, 5]);
  });

  it('moves one end at a time', () => {
    const { el } = shown(Element, 'hello');
    el.setSelectionRange(1, 2);
    el.selectionStart = 3;
    expect(range(el)).toEqual([3, 3]);
    el.selectionEnd = 5;
    expect(range(el)).toEqual([3, 5]);
    el.selectionEnd = 1;
    expect(range(el)).toEqual([1, 1]);
  });

  it('has the direction code gave it until the user selects', () => {
    const { el, native } = shown(Element, 'hello');
    expect(el.selectionDirection).toBe('none');
    el.setSelectionRange(1, 3, 'backward');
    expect(el.selectionDirection).toBe('backward');
    native.range = [0, 2];
    expect(el.selectionDirection).toBe('none');
  });

  it('can be set before the field is shown', () => {
    const el = new Element() as any;
    el.value = 'hello';
    expect(range(el)).toEqual([5, 5]);
    el.setSelectionRange(1, 3);
    expect(range(el)).toEqual([1, 3]);
    el.value = 'hello';
    expect(range(el)).toEqual([1, 3]);
    el.value = 'other text';
    expect(range(el)).toEqual([10, 10]);
  });

  it('follows setRangeText', () => {
    const { el } = shown(Element, 'one two three');
    el.setSelectionRange(4, 7);
    el.setRangeText('2');
    expect([el.value, ...range(el)]).toEqual(['one 2 three', 4, 5]);
    el.setSelectionRange(6, 11);
    el.setRangeText('1', 0, 3);
    expect([el.value, ...range(el)]).toEqual(['1 2 three', 4, 9]);
    el.setRangeText('3', 4, 9, 'end');
    expect([el.value, ...range(el)]).toEqual(['1 2 3', 5, 5]);
    el.setRangeText('zero ', 0, 0, 'select');
    expect([el.value, ...range(el)]).toEqual(['zero 1 2 3', 0, 5]);
    el.setRangeText('0', 0, 4, 'start');
    expect([el.value, ...range(el)]).toEqual(['0 1 2 3', 0, 0]);
    const reversed = expect.objectContaining({ name: 'IndexSizeError' });
    expect(() => el.setRangeText('x', 3, 1)).toThrow(reversed);
    expect(() => el.setRangeText('x', 99, 50)).toThrow(reversed);
    el.setRangeText('!', 50, 99);
    expect(el.value).toBe('0 1 2 3!');
  });
});

describe('input types without a selection', () => {
  it.each(['email', 'number', 'checkbox', 'range'])('%s', (type) => {
    const { el, native } = shown(Input, '12', type);
    expect([el.selectionStart, el.selectionEnd, el.selectionDirection]).toEqual([null, null, null]);
    const invalid = expect.objectContaining({ name: 'InvalidStateError' });
    expect(() => el.setSelectionRange(0, 1)).toThrow(invalid);
    expect(() => (el.selectionStart = 0)).toThrow(invalid);
    expect(() => el.setRangeText('x')).toThrow(invalid);
    // Text can still be selected as a whole.
    el.select();
    expect(native.setSelection.mock.calls).toEqual(type === 'email' || type === 'number' ? [[0, 2]] : []);
  });
});

describe('CompositionEvent', () => {
  it('has the text being composed', () => {
    const event = new CompositionEvent() as any;
    event[native_] = { getData: () => 'に' };
    expect(event.data).toBe('に');
    event[native_] = { getData: () => null };
    expect(event.data).toBe('');
  });
});
