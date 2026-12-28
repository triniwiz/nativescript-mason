import { describe, expect, it, vi } from 'vitest';
import { native_ } from './symbols';
import { Input } from './input';

describe('the selection of a password field on Windows', () => {
  it('is what code selected, else the end of the text', () => {
    const el = new Input() as any;
    el.type = 'password';
    // PasswordBox always answers 0.
    const native = { text: 'secret', getValue: () => native.text, setValue: (text: string) => (native.text = text), SelectionStart: 0, SelectionEnd: 0, Select: vi.fn() };
    el[native_] = native;
    const range = () => [el.selectionStart, el.selectionEnd];
    expect(range()).toEqual([6, 6]);
    el.setRangeText('s');
    expect(native.text).toBe('secrets');
    el.setSelectionRange(0, 3);
    expect(native.Select).toHaveBeenLastCalledWith(0, 3);
    expect(range()).toEqual([0, 3]);
    native.text = 'secrets!';
    expect(range()).toEqual([8, 8]);
  });
});
