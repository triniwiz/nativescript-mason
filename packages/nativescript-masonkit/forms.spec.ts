import { afterEach, describe, expect, it, vi } from 'vitest';
import { Button } from './button';
import { fireEvent } from './forms';
import { Input } from './input';
import { TextArea } from './textarea';
import { Option, Select } from './select';
import { Div, Fieldset, Form, Label, Legend } from './web';

const weakRef = WeakRef.prototype as any;
weakRef.get ??= function (this: WeakRef<object>) {
  return this.deref();
};

const loaded: any[] = [];

function make(Element: any, props: Record<string, unknown> = {}, ...children: any[]): any {
  const element = new Element();
  Object.assign(element, props);
  for (const child of children) element.addChild(child);
  return element;
}

const input = (props: Record<string, unknown> = {}) => make(Input, props);

function load(root: any) {
  root.callLoaded();
  loaded.push(root);
  return root;
}

afterEach(() => {
  for (const root of loaded.splice(0)) root.callUnloaded();
});

const enter = (control: any) => fireEvent(control, 'keydown', { key: 'Enter' }, { cancelable: true });

describe('submitting', () => {
  it('raises submit for a click on a submit button and names it', () => {
    const button = make(Button);
    const form = load(make(Form, {}, make(Div, {}, input({ name: 'a' }), button)));
    const submit = vi.fn();
    form.on('submit', submit);
    button.click();
    expect(submit).toHaveBeenCalledTimes(1);
    expect(submit.mock.calls[0][0].submitter).toBe(button);
    button.type = 'button';
    button.click();
    expect(submit).toHaveBeenCalledTimes(1);
  });

  it('is stopped by a listener that prevents the click, and by a disabled button', () => {
    const button = make(Button);
    const form = load(make(Form, {}, button));
    const submit = vi.fn();
    form.on('submit', submit);
    // Registered on the form, so it runs after the button's own listener.
    form.on('click', (event: any) => event.preventDefault());
    button.click();
    button.disabled = true;
    button.click();
    expect(submit).not.toHaveBeenCalled();
  });

  it('happens on Enter: through the submit button, or for a lone field', () => {
    const alone = input();
    const single = load(make(Form, {}, alone, input({ type: 'checkbox' })));
    const first = vi.fn();
    single.on('submit', first);
    enter(alone);
    expect(first).toHaveBeenCalledTimes(1);

    const field = input();
    const button = make(Button);
    const pressed = vi.fn();
    button.on('click', pressed);
    const form = load(make(Form, {}, field, input(), button));
    const submit = vi.fn();
    form.on('submit', submit);
    enter(field);
    expect(pressed).toHaveBeenCalledTimes(1);
    expect(submit).toHaveBeenCalledTimes(1);

    const two = input();
    const none = load(make(Form, {}, two, input()));
    const never = vi.fn();
    none.on('submit', never);
    enter(two);
    enter(load(make(Form, {}, make(TextArea))));
    expect(never).not.toHaveBeenCalled();
  });

  it('is held back by an invalid control, unless told not to check', () => {
    const field = input({ required: true });
    const form = load(make(Form, {}, field));
    const submit = vi.fn();
    const invalid = vi.fn();
    form.on('submit', submit);
    field.on('invalid', invalid);
    field.focus = vi.fn();
    form.requestSubmit();
    expect(submit).not.toHaveBeenCalled();
    expect(invalid).toHaveBeenCalledTimes(1);
    expect(field.focus).toHaveBeenCalledTimes(1);
    const draft = make(Button, { formnovalidate: '' });
    form.addChild(draft);
    draft.click();
    expect(submit).toHaveBeenCalledTimes(1);
    form.novalidate = '';
    form.requestSubmit();
    expect(submit).toHaveBeenCalledTimes(2);
  });

  it('takes controls elsewhere on the page that name the form', () => {
    const outside = make(Button, { form: 'signup' });
    const form = make(Form, { id: 'signup' }, input({ name: 'a' }));
    load(make(Div, {}, form, outside));
    const submit = vi.fn();
    form.on('submit', submit);
    expect(outside.form).toBe(form);
    expect(form.elements).toContain(outside);
    outside.click();
    expect(submit).toHaveBeenCalledTimes(1);
  });
});

describe('entries', () => {
  it('has the named controls that are enabled and checked', () => {
    const save = make(Button, { name: 'action', value: 'save' });
    const choice = make(Select, { name: 'size' }, make(Option, { value: 's', text: 'Small' }), make(Option, { value: 'l', text: 'Large' }));
    choice.value = 'l';
    const form = load(make(Form, {}, input({ name: 'user', value: 'ann' }), input({ value: 'no name' }), input({ name: 'off', value: 'x', disabled: true }), input({ name: 'news', type: 'checkbox', checked: true, value: 'yes' }), input({ name: 'terms', type: 'checkbox', value: 'yes' }), make(TextArea, { name: 'bio', value: 'hi' }), choice, save));
    const sent = [
      ['user', 'ann'],
      ['news', 'yes'],
      ['bio', 'hi'],
      ['size', 'l'],
    ];
    expect(form.entries()).toEqual(sent);
    expect(form.entries(save)).toEqual([...sent, ['action', 'save']]);
  });
});

describe('reset', () => {
  it('puts back what each control started with', () => {
    const text = input({ value: 'start' });
    const box = input({ type: 'checkbox', checked: true });
    const button = make(Button, { type: 'reset' });
    const form = load(make(Form, {}, text, box, button));
    text.value = 'changed';
    box.checked = false;
    form.once('reset', (event: any) => event.preventDefault());
    button.click();
    expect(text.value).toBe('changed');
    button.click();
    expect(text.value).toBe('start');
    expect(box.checked).toBe(true);
  });
});

describe('disabled', () => {
  it('follows the fieldset, except inside its legend', () => {
    const own = input({ disabled: true });
    const plain = input();
    const inLegend = input();
    const set = make(Fieldset, {}, make(Legend, {}, inLegend), own, make(Div, {}, plain));
    load(set);
    set.disabled = '';
    expect([own, plain, inLegend].map((c) => c.isEnabled)).toEqual([false, false, true]);
    expect(plain.disabled).toBe(false);
    set.disabled = false;
    expect([own, plain, inLegend].map((c) => c.isEnabled)).toEqual([false, true, true]);
  });

  it('leaves isEnabled alone until one of them has a say', () => {
    const field = input({ isEnabled: false });
    load(make(Form, {}, field));
    expect(field.isEnabled).toBe(false);
    expect(field.disabled).toBe(true);
    field.disabled = false;
    expect(field.isEnabled).toBe(true);
  });

  it('preserves own isEnabled=false across fieldset disable/enable', () => {
    const field = input({ isEnabled: false });
    const other = input();
    const set = make(Fieldset, {}, field, other);
    load(set);
    set.disabled = true;
    expect([field.isEnabled, other.isEnabled]).toEqual([false, false]);
    expect([field.disabled, other.disabled]).toEqual([true, false]);
    set.disabled = false;
    expect([field.isEnabled, other.isEnabled]).toEqual([false, true]);
    expect(field.disabled).toBe(true);

    // Also when initially loaded inside an already-disabled fieldset.
    const pre = input({ isEnabled: false });
    const disabledSet = make(Fieldset, { disabled: true }, pre);
    load(disabledSet);
    expect(pre.isEnabled).toBe(false);
    disabledSet.disabled = false;
    expect(pre.isEnabled).toBe(false);
  });
});

describe('<label>', () => {
  it('clicks the check box inside it, and leaves clicks on the box alone', () => {
    const box = input({ type: 'checkbox' });
    const label = load(make(Label, {}, box));
    box.click = vi.fn();
    fireEvent(label, 'click', {}, { cancelable: true });
    expect(box.click).toHaveBeenCalledTimes(1);
    fireEvent(box, 'click', {}, { cancelable: true });
    expect(box.click).toHaveBeenCalledTimes(1);
  });

  it('focuses the field its for names, in whatever order they load', () => {
    const label = make(Label, { for: 'email' });
    const root = load(make(Div, {}, label));
    const field = input({ id: 'email' });
    field.focus = vi.fn();
    root.addChild(field);
    expect(label.control).toBe(field);
    fireEvent(label, 'click', {}, { cancelable: true });
    expect(field.focus).toHaveBeenCalledTimes(1);
    fireEvent(label, 'click', {}, { cancelable: true }).preventDefault();
    label.once('click', (event: any) => event.preventDefault());
    fireEvent(label, 'click', {}, { cancelable: true });
    expect(field.focus).toHaveBeenCalledTimes(2);
  });

  it('names its control', () => {
    const field = input({ id: 'name' });
    const label = make(Label, { htmlFor: 'name' });
    label._children.push({ data: '  Full\n name ' });
    load(make(Div, {}, label, field));
    expect(field._ariaDefault('aria-label')).toBe('Full name');
  });
});

describe('validation', () => {
  it('reports the problem, and a custom one until it is cleared', () => {
    const field = input({ type: 'email', value: 'x' });
    expect(field.validity.typeMismatch).toBe(true);
    expect(field.validationMessage).toBe('Please enter an email address.');
    field.value = 'a@b.co';
    expect(field.checkValidity()).toBe(true);
    field.setCustomValidity('Taken');
    expect(field.validationMessage).toBe('Taken');
    expect(field.checkValidity()).toBe(false);
    field.setCustomValidity('');
    expect(field.validity.valid).toBe(true);
  });

  it('skips controls that cannot be edited', () => {
    const field = input({ required: true });
    expect(field.validity.valid).toBe(false);
    field.readOnly = true;
    expect(field.willValidate).toBe(false);
    expect(field.validity.valid).toBe(true);
    expect(make(Button).willValidate).toBe(false);
  });

  it('needs one checked radio in the group', () => {
    const a = input({ type: 'radio', name: 'g', required: true });
    const b = input({ type: 'radio', name: 'g' });
    load(make(Form, {}, a, b));
    expect(a.validity.valueMissing).toBe(true);
    b.checked = true;
    expect(a.validity.valueMissing).toBe(false);
  });

  it('keeps the pseudo-classes in step', () => {
    const field = input({ required: true, placeholder: 'Name' });
    load(make(Form, {}, field));
    field._stateHandler(true);
    const has = (name: string) => field.cssPseudoClasses.has(name);
    expect(['invalid', 'required', 'placeholder-shown', 'read-write'].every(has)).toBe(true);
    expect(has('user-invalid')).toBe(false);
    field.checkValidity();
    expect(has('user-invalid')).toBe(true);
    field.required = false;
    expect(has('valid') && has('optional') && !has('invalid')).toBe(true);
    field._stateHandler(false);
  });

  it('skips focus when an invalid listener calls preventDefault()', () => {
    const first = input({ required: true });
    const second = input({ required: true });
    const form = load(make(Form, {}, first, second));
    first.focus = vi.fn();
    second.focus = vi.fn();
    first.on('invalid', (event: any) => event.preventDefault());

    expect(first.reportValidity()).toBe(false);
    expect(first.focus).not.toHaveBeenCalled();

    expect(form.reportValidity()).toBe(false);
    expect(first.focus).not.toHaveBeenCalled();
    expect(second.focus).toHaveBeenCalledTimes(1);

    second.on('invalid', (event: any) => event.preventDefault());
    expect(form.reportValidity()).toBe(false);
    expect(second.focus).toHaveBeenCalledTimes(1);
  });
});

describe('attributes', () => {
  it('read as HTML writes them', () => {
    const field = input({ readonly: '', maxlength: '12', minlength: 'x' });
    expect(field.readOnly).toBe(true);
    expect(field.maxLength).toBe(12);
    expect(field.minLength).toBe(-1);
    field.readOnly = 'false';
    expect(field.readOnly).toBe(false);
    expect(make(Button, { type: 'nonsense' }).type).toBe('submit');
  });
});
