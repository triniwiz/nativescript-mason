import { beforeEach, describe, expect, it, vi } from 'vitest';
import { native_ } from './symbols';
import { OptGroup, Option, Select } from './select';

const settled = () => Promise.resolve();

function option(text: string, extra: Record<string, unknown> = {}): any {
  const element = new Option() as any;
  element.insertBefore({ nodeType: 3, data: text }, null);
  return Object.assign(element, extra);
}

function select(...children: any[]): any {
  const element = new Select() as any;
  for (const child of children) element.addChild(child);
  return element;
}

/** Gives the select a native control that remembers what it's told. */
function attach(element: any) {
  const native: any = { options: '', index: -1 };
  Object.assign(native, {
    setOptions: vi.fn((value: string) => (native.options = value)),
    setSelectedIndex: vi.fn((value: number) => (native.index = value)),
    getSelectedIndex: () => native.index,
  });
  element[native_] = native;
  element._optionsChanged();
  return native;
}

describe('<select>', () => {
  let element: any;
  beforeEach(() => {
    element = select(option(' One '), option('Two', { value: '2' }), option('Three'));
  });

  it('chooses the first option until told otherwise', () => {
    expect(element.selectedIndex).toBe(0);
    expect(element.value).toBe('One');
    expect(element.length).toBe(3);
    element.value = '2';
    expect(element.selectedIndex).toBe(1);
    expect(element.selectedOptions[0].text).toBe('Two');
    element.selectedIndex = 2;
    expect(element.value).toBe('Three');
    element.selectedIndex = -1;
    expect(element.value).toBe('');
  });

  it('skips disabled options for its default, and has nothing for an unknown value', () => {
    element.options[0].disabled = true;
    expect(element.selectedIndex).toBe(1);
    element.value = 'nope';
    expect(element.selectedIndex).toBe(-1);
    expect(element.value).toBe('');
  });

  it('chooses an option that arrives after its value was set', () => {
    element.value = 'late';
    expect(element.value).toBe('');
    element.addChild(option('Late', { value: 'late' }));
    expect(element.value).toBe('late');
  });

  it('starts with the option marked selected and resets to it', () => {
    element.options[2].selected = true;
    expect(element.value).toBe('Three');
    element.value = '2';
    element._begun = true;
    element._resetValue();
    expect(element.value).toBe('2');
  });

  it('keeps the choice when options are added or removed around it', () => {
    element.value = '2';
    element.removeChild(element.options[0]);
    expect(element.selectedIndex).toBe(0);
    expect(element.value).toBe('2');
    element.removeChild(element.options[0]);
    expect(element.value).toBe('Three');
  });

  it('sends the menu once, with groups and disabled options', async () => {
    const group = new OptGroup() as any;
    group.label = 'More';
    group.addChild(option('Four'));
    group.addChild(option('Five', { disabled: true }));
    element.addChild(group);
    const native = attach(element);
    await settled();
    expect(native.setOptions).toHaveBeenCalledTimes(1);
    expect(native.options.split('\x1e')).toEqual(['\x1fOne', '\x1fTwo', '\x1fThree', 'g\x1fMore', 'i\x1fFour', 'id\x1fFive']);
    expect(native.index).toBe(0);
    group.disabled = true;
    await settled();
    expect(native.options).toContain('id\x1fFour');
  });

  it('reads what the user picked', async () => {
    const native = attach(element);
    await settled();
    native.index = 2;
    expect(element.value).toBe('Three');
    expect(element.options[2].selected).toBe(true);
    element.addChild(option('Four'));
    await settled();
    expect(native.index).toBe(2);
  });

  it('follows a text node that changes', async () => {
    const native = attach(element);
    await settled();
    // Text nodes of DOM-like renderers have `data` on their prototype.
    class TextNode {
      nodeType = 3;
      _data = 'A';
      get data() {
        return this._data;
      }
      set data(value) {
        this._data = value;
      }
    }
    const text = new TextNode();
    const late = new Option() as any;
    late.insertBefore(text, null);
    element.addChild(late);
    await settled();
    expect(native.options).toContain('\x1fA');
    text.data = 'B';
    await settled();
    expect(native.options).toContain('\x1fB');
  });

  it('ignores the white space between options', () => {
    element.insertBefore({ nodeType: 3, data: '\n  ' }, null);
    expect(element.length).toBe(3);
  });
});
