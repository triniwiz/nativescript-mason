import { describe, expect, it, vi } from 'vitest';
import { native_ } from './symbols';
import { masonHost } from '../../tools/testing/mason-test-kit/style-hosts';
import { Input } from './input';
import { TextArea } from './textarea';
import { acceptProperty, appearanceProperty, multipleProperty, parseAppearance, placeholderProperty, syncCheckedPseudoClass, typeProperty } from './input/common';

function inputWithNative(nativeView: Record<string, unknown>) {
  const input = new Input() as any;
  input[native_] = nativeView;
  return input;
}

describe('HTML input property bridge', () => {
  it('forwards file accept and multiple to the native control', () => {
    const native = {
      setAccept: vi.fn(),
      setMultiple: vi.fn(),
    };
    const input = inputWithNative(native);

    input[acceptProperty.setNative]('image/*');
    input[multipleProperty.setNative](true);

    expect(native.setAccept).toHaveBeenCalledWith('image/*');
    expect(native.setMultiple).toHaveBeenCalledWith(true);
  });

  it('keeps text input attributes available before native view creation', () => {
    const input = new Input() as any;

    input.value = 'hello';
    input.placeholder = 'Search';
    input.type = 'search';

    expect(input.value).toBe('hello');
    expect(input.placeholder).toBe('Search');
    expect(input.type).toBe('search');
  });
});

describe('placeholder', () => {
  it.each([
    ['input', Input],
    ['textarea', TextArea],
  ])('sends an unset %s placeholder to the native view as an empty string', (_name, Element) => {
    const setPlaceholder = vi.fn();
    const element = new Element() as any;
    element[native_] = { setPlaceholder };

    element[placeholderProperty.setNative](undefined);
    element[placeholderProperty.setNative](null);

    expect(setPlaceholder.mock.calls).toEqual([[''], ['']]);
  });

  describe.each([
    ['input', Input],
    ['textarea', TextArea],
  ])('on %s', (_name, Element) => {
    it.each<[unknown, string]>([
      [5, '5'],
      [0, '0'],
      [false, 'false'],
      [null, ''],
      [undefined, ''],
    ])('is a string: %j becomes %j', (value, text) => {
      const setPlaceholder = vi.fn();
      const element = new Element() as any;
      element[native_] = { setPlaceholder };
      element._resumeNativeUpdates(element._suspendNativeUpdatesCount);
      element.placeholder = 'before';
      element.placeholder = value;

      expect(setPlaceholder.mock.calls).toEqual([['before'], [text]]);
      expect(element.placeholder).toBe(text);
    });
  });
});

describe('Input.checked', () => {
  it('is a boolean held apart from value before the native view exists', () => {
    const input = new Input() as any;
    input.type = 'checkbox';

    expect(input.checked).toBe(false);
    input.value = 'on';
    input.checked = 1;

    expect(input.checked).toBe(true);
    expect(input.value).toBe('on');
  });

  it('reads and writes the native checked state', () => {
    let state = false;
    const native = {
      getChecked: vi.fn(() => state),
      setChecked: vi.fn((v: boolean) => (state = v)),
      getValue: vi.fn(() => 'on'),
      setValue: vi.fn(),
    };
    const input = inputWithNative(native);

    input.checked = true;

    expect(native.setChecked).toHaveBeenCalledWith(true);
    expect(native.setValue).not.toHaveBeenCalled();
    expect(input.checked).toBe(true);
  });
});

describe('Input.value', () => {
  it('never hands the native setter a non-string', () => {
    const native = { setValue: vi.fn(), getValue: vi.fn() };
    const input = inputWithNative(native);

    input.value = true;
    input.value = 42;
    input.value = null;

    expect(native.setValue.mock.calls).toEqual([['true'], ['42'], ['']]);
  });

  it.each([
    ['Input', Input],
    ['TextArea', TextArea],
  ])('defines an own value accessor descriptor directly on %s.prototype', (_name, Element) => {
    let state = '';
    const el = new Element() as any;
    el[native_] = {
      getValue: vi.fn(() => state),
      setValue: vi.fn((v: string) => (state = v)),
    };

    const desc = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value');
    expect(desc).toBeDefined();
    expect(typeof desc?.get).toBe('function');
    expect(typeof desc?.set).toBe('function');
    expect(desc?.configurable).toBe(true);

    desc!.set!.call(el, 'hello');
    expect(desc!.get!.call(el)).toBe('hello');
    expect(el.value).toBe('hello');
  });
});

describe('TextArea', () => {
  it('has value but no checked, as on the web', () => {
    const textarea = new TextArea() as any;
    expect('value' in textarea).toBe(true);
    expect('checked' in textarea).toBe(false);
  });
});

describe('text inside a <textarea>', () => {
  const text = (data: string) => ({ data, nodeType: 3 });

  it('is its default value', () => {
    const textarea = new TextArea() as any;
    const second = text(' two');
    textarea.insertBefore(second, null);
    textarea.insertBefore(text('one'), second);
    expect(textarea.value).toBe('one two');
    expect(textarea.defaultValue).toBe('one two');
    textarea.removeChild(second);
    expect(textarea.value).toBe('one');
    textarea.value = 'typed';
    textarea.textContent = 'other';
    expect(textarea.value).toBe('typed');
    expect(textarea.defaultValue).toBe('other');
  });
});

describe('CSS appearance', () => {
  it.each([
    ['none', 'none'],
    [' NONE ', 'none'],
    ['auto', 'auto'],
    // Every keyword but none renders the native control.
    ['menulist-button', 'auto'],
    ['textfield', 'auto'],
    ['initial', 'auto'],
    ['', 'auto'],
    [undefined, 'auto'],
    [42, 'auto'],
  ])('%j parses to %s', (value, expected) => {
    expect(parseAppearance(value)).toBe(expected);
  });

  it('is a CSS property a stylesheet reaches by its CSS name', () => {
    // How core's CssState assigns a declaration.
    const { style } = masonHost();
    expect(appearanceProperty.cssLocalName).toBe('appearance');
    expect((style as any).appearance).toBe('auto');

    (style as any)['css:appearance'] = 'none';
    expect((style as any).appearance).toBe('none');

    (style as any)['css:appearance'] = 'menulist-button';
    expect((style as any).appearance).toBe('auto');
  });

  it('forwards to the native control', () => {
    const native = { setAppearance: vi.fn() };
    const input = inputWithNative(native);

    input[appearanceProperty.setNative]('none');
    input[appearanceProperty.setNative]('auto');

    expect(native.setAppearance.mock.calls.map(([value]) => value.toString())).toEqual(['org.nativescript.mason.masonkit.Input.Appearance.None', 'org.nativescript.mason.masonkit.Input.Appearance.Auto']);
  });
});

describe(':checked', () => {
  function checkableWithNative(type: string) {
    let state = false;
    const native = {
      getChecked: vi.fn(() => state),
      setChecked: vi.fn((v: boolean) => (state = v)),
      setType: vi.fn(),
      setOnCheckedChange: vi.fn(),
      // A tap: the native control changes its own state.
      tap(value: boolean) {
        state = value;
      },
    };
    const input = inputWithNative(native);
    input.type = type;
    return { input, native };
  }

  it('follows checked from code before the native view exists', () => {
    const input = new Input() as any;
    input.type = 'checkbox';

    input.checked = true;
    expect(input.cssPseudoClasses.has('checked')).toBe(true);

    input.checked = false;
    expect(input.cssPseudoClasses.has('checked')).toBe(false);
  });

  it('follows checked from code on the native view', () => {
    const { input, native } = checkableWithNative('radio');

    input.checked = true;
    expect(native.setChecked).toHaveBeenCalledWith(true);
    expect(input.cssPseudoClasses.has('checked')).toBe(true);

    input.checked = false;
    expect(input.cssPseudoClasses.has('checked')).toBe(false);
  });

  it('only matches a checkbox or radio, as on the web', () => {
    const input = new Input() as any;
    input.checked = true;
    expect(input.cssPseudoClasses.has('checked')).toBe(false);

    input.type = 'checkbox';
    expect(input.cssPseudoClasses.has('checked')).toBe(true);

    input.type = 'text';
    expect(input.cssPseudoClasses.has('checked')).toBe(false);
  });

  it('notifies the selector engine only when the state changes', () => {
    const input = new Input() as any;
    input.type = 'checkbox';
    const changed = vi.fn();
    input.on(':checked', changed);

    input.checked = true;
    input.checked = true;
    input.checked = false;
    input.checked = false;

    expect(changed).toHaveBeenCalledTimes(2);
  });

  it('follows a tap the native view reports', () => {
    const { input, native } = checkableWithNative('checkbox');

    native.tap(true);
    input[syncCheckedPseudoClass]();
    expect(input.cssPseudoClasses.has('checked')).toBe(true);

    native.tap(false);
    input[syncCheckedPseudoClass]();
    expect(input.cssPseudoClasses.has('checked')).toBe(false);
  });

  it('listens for native changes once the native view exists, and applies a pending checked', () => {
    const g = globalThis as any;
    const previous = g.kotlin;
    g.kotlin = {
      jvm: {
        functions: {
          Function1: class {
            constructor(impl: object) {
              Object.assign(this, impl);
            }
          },
        },
      },
    };
    try {
      const input = new Input() as any;
      input.type = 'checkbox';
      input.checked = true;

      const { native } = checkableWithNative('checkbox');
      input[native_] = native;
      input.initNativeView();

      expect(native.setChecked).toHaveBeenCalledWith(true);
      expect(input.cssPseudoClasses.has('checked')).toBe(true);
      expect(native.setOnCheckedChange).toHaveBeenCalledTimes(1);

      const listener = native.setOnCheckedChange.mock.calls[0][0];
      native.tap(false);
      listener.invoke(false);
      expect(input.cssPseudoClasses.has('checked')).toBe(false);
    } finally {
      g.kotlin = previous;
    }
  });
});

describe('radio groups', () => {
  // Core's Style calls NativeScript's WeakRef.get(); Node's only has deref().
  const weakRef = WeakRef.prototype as any;
  weakRef.get ??= function (this: WeakRef<object>) {
    return this.deref();
  };

  function radio(name: string, native?: Record<string, unknown>) {
    const input = (native ? inputWithNative(native) : new Input()) as any;
    input.type = 'radio';
    input.name = name;
    input.onLoaded();
    return input;
  }

  function nativeRadio() {
    let state = false;
    return {
      get state() {
        return state;
      },
      tap() {
        state = true;
      },
      getChecked: () => state,
      setChecked: vi.fn((v: boolean) => (state = v)),
      getValue: () => 'on',
      setValue: vi.fn(),
    };
  }

  it('checking one unchecks the others with its name', () => {
    const [a, b, c] = ['size', 'size', 'size'].map((name) => radio(name));
    const other = radio('color');
    a.checked = true;
    other.checked = true;
    b.checked = true;
    expect([a.checked, b.checked, c.checked, other.checked]).toEqual([false, true, false, true]);
    expect(a.cssPseudoClasses.has('checked')).toBe(false);
    expect(b.cssPseudoClasses.has('checked')).toBe(true);
  });

  it('a native tap unchecks the others', () => {
    const tapped = nativeRadio();
    const checked = nativeRadio();
    const a = radio('tap', checked);
    const b = radio('tap', tapped);
    a.checked = true;
    // What the platform's checked-change callback does after a tap.
    tapped.tap();
    b[syncCheckedPseudoClass]();
    expect(checked.setChecked).toHaveBeenLastCalledWith(false);
    expect(a.checked).toBe(false);
    expect(b.checked).toBe(true);
  });

  it('leaves radios without a name, checkboxes and unloaded radios alone', () => {
    const a = radio('');
    const b = radio('');
    a.checked = true;
    b.checked = true;
    expect(a.checked).toBe(true);

    const box = radio('mixed');
    box.type = 'checkbox';
    box.checked = true;
    const c = radio('mixed');
    c.checked = true;
    expect(box.checked).toBe(true);

    const d = radio('gone');
    const e = radio('gone');
    d.checked = true;
    d.onUnloaded();
    e.checked = true;
    expect(d.checked).toBe(true);
  });

  it('a checked radio that joins a group, or is renamed into one, wins', () => {
    const a = radio('join');
    a.checked = true;
    const b = new Input() as any;
    b.type = 'radio';
    b.name = 'join';
    b.checked = true;
    b.onLoaded();
    expect(a.checked).toBe(false);

    const c = radio('elsewhere');
    c.checked = true;
    c.name = 'join';
    expect(b.checked).toBe(false);
    expect(c.checked).toBe(true);
  });
});

describe('hidden input', () => {
  it('sets type to hidden and forwards Input.Type.Hidden to the native view', () => {
    const native = {
      setType: vi.fn(),
    };
    const input = inputWithNative(native);

    input.type = 'hidden';
    input[typeProperty.setNative]('hidden');

    expect(input.type).toBe('hidden');
    expect(native.setType.mock.calls.map(([value]) => value.toString())).toEqual(['org.nativescript.mason.masonkit.Input.Type.Hidden']);
  });

  it('persists value and name before and after native view attachment', () => {
    let nativeValue = '';
    const native = {
      getValue: vi.fn(() => nativeValue),
      setValue: vi.fn((v: string) => (nativeValue = v)),
      setChecked: vi.fn(),
      getChecked: vi.fn(() => false),
      setOnCheckedChange: vi.fn(),
    };

    const input = new Input() as any;
    input.type = 'hidden';
    input.name = 'haptics';
    input.value = 'on';

    expect(input.type).toBe('hidden');
    expect(input.name).toBe('haptics');
    expect(input.value).toBe('on');

    const g = globalThis as any;
    const previous = g.kotlin;
    g.kotlin = {
      jvm: {
        functions: {
          Function1: class {
            constructor(impl: object) {
              Object.assign(this, impl);
            }
          },
        },
      },
    };
    try {
      input[native_] = native;
      input.initNativeView();

      expect(native.setValue).toHaveBeenCalledWith('on');
      expect(input.value).toBe('on');
      expect(input.name).toBe('haptics');

      input.value = 'off';
      expect(native.setValue).toHaveBeenLastCalledWith('off');
      expect(input.value).toBe('off');
    } finally {
      g.kotlin = previous;
    }
  });

  it('transitions dynamically between text and hidden while keeping value, name, and :checked false', () => {
    let nativeValue = 'secret';
    const native = {
      setType: vi.fn(),
      getValue: vi.fn(() => nativeValue),
      setValue: vi.fn((v: string) => (nativeValue = v)),
      getChecked: vi.fn(() => true),
      setChecked: vi.fn(),
    };
    const input = inputWithNative(native);
    input.name = 'token';
    input.value = 'secret';
    input.checked = true;

    input.type = 'hidden';
    input[typeProperty.setNative]('hidden');
    expect(input.type).toBe('hidden');
    expect(input.value).toBe('secret');
    expect(input.name).toBe('token');
    expect(input.cssPseudoClasses.has('checked')).toBe(false);

    input.type = 'text';
    input[typeProperty.setNative]('text');
    expect(input.type).toBe('text');
    expect(input.value).toBe('secret');
    expect(input.name).toBe('token');
    expect(input.cssPseudoClasses.has('checked')).toBe(false);

    expect(native.setType.mock.calls.map(([value]) => value.toString())).toEqual(['org.nativescript.mason.masonkit.Input.Type.Hidden', 'org.nativescript.mason.masonkit.Input.Type.Text']);
  });
});
