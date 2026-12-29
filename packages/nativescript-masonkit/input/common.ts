import { booleanConverter, CoercibleProperty, CssProperty, Property, PseudoClassHandler, Style } from '@nativescript/core';
import { ViewBase } from '../common';
import { InputType } from '..';
import { uaText_, native_ } from '../symbols';
import { applyAria } from '../aria';
import { CONTROL_STATES, controlLoaded, controlUnloaded, defineAttribute, defineControl, flag, formOf, labelText, syncStates, watchStates, wireControl } from '../forms';
import type { ValidityState } from '../form-validity';

export const defaultValueProperty = Symbol('input:default:value');
export const getValueProperty = Symbol('input:get:value');
export const setValueProperty = Symbol('input:set:value');
const defaultValueState = Symbol('input:default:state');
const initialValue = Symbol('input:initial:value');
const initialChecked = Symbol('input:initial:checked');
const wasLoaded = Symbol('input:loaded');
export const pendingValue = Symbol('input:pending:value');
export const getCheckedProperty = Symbol('input:get:checked');
export const setCheckedProperty = Symbol('input:set:checked');
export const pendingChecked = Symbol('input:pending:checked');
export const syncCheckedPseudoClass = Symbol('input:sync:checked');
const checkedState = Symbol('input:checked');

export type InputAppearance = 'auto' | 'none';

/**
 * CSS `appearance`. Only `none` turns the native control off; `menulist-button`, `textfield`
 * and every other keyword render the control as `auto` does.
 */
export function parseAppearance(value: unknown): InputAppearance {
  return typeof value === 'string' && value.trim().toLowerCase() === 'none' ? 'none' : 'auto';
}

function isCheckable(type: InputType): boolean {
  return type === 'checkbox' || type === 'radio';
}

/** An `input` event with core's `textChange` fields added; `object` and `eventName` are read-only getters. */
function asTextChange(event: any, owner: InputBase) {
  if (!event || typeof event !== 'object') {
    return { eventName: 'textChange', object: owner, propertyName: 'text', value: owner.value };
  }
  event.propertyName = 'text';
  event.value = owner.value;
  return event;
}

export type SelectionDirection = 'forward' | 'backward' | 'none';

/** The types whose selection can be read, as in HTML. */
const SELECTABLE = new Set<string>(['text', 'search', 'url', 'tel', 'password']);
/** Types without text to select. */
const TEXTLESS = new Set<string>(['button', 'submit', 'reset', 'checkbox', 'radio', 'range', 'color', 'file', 'hidden', 'date', 'select']);

function selectionError(name: string, message: string): Error {
  const error = new Error(message);
  error.name = name;
  return error;
}

export class InputBase extends ViewBase {
  get _hasGeneratedContent() {
    return false;
  }

  _defaultTabIndex(): number {
    return 0;
  }

  declare type: InputType;
  declare disabled: boolean;
  declare readOnly: boolean;
  declare required: boolean;
  declare autofocus: boolean;
  declare minLength: number;
  declare maxLength: number;
  declare form: any;
  declare readonly willValidate: boolean;
  declare readonly validity: ValidityState;
  declare readonly validationMessage: string;
  declare setCustomValidity: (message: string) => void;
  declare checkValidity: () => boolean;
  declare reportValidity: () => boolean;
  [pendingValue]: any = null;
  /** The `input` listener standing in for each `textChange` listener. */
  private _textChangeListeners: Map<any, (event: any) => void> | undefined;

  /** `textChange`, core's TextField event, fires with every `input`, carrying its `value`. */
  public addEventListener(arg: string, callback: any, thisArg?: any, once?: boolean) {
    if (arg !== 'textChange' || typeof callback !== 'function') {
      super.addEventListener(arg, callback, thisArg, once);
      return;
    }
    const listeners = (this._textChangeListeners ??= new Map());
    if (listeners.has(callback)) return;
    const owner = this;
    const listener = function (this: unknown, event: any) {
      if (once) listeners.delete(callback);
      callback.call(this, asTextChange(event, owner));
    };
    listeners.set(callback, listener);
    super.addEventListener('input', listener, thisArg, once);
  }

  public removeEventListener(arg: string, callback?: any, thisArg?: any) {
    if (arg !== 'textChange') {
      super.removeEventListener(arg, callback, thisArg);
      return;
    }
    const listeners = this._textChangeListeners;
    if (!listeners) return;
    // With no callback, as core's `off(name)`, all are removed.
    for (const [key, listener] of [...listeners]) {
      if (callback !== undefined && key !== callback) continue;
      listeners.delete(key);
      super.removeEventListener('input', listener, thisArg);
    }
  }

  [defaultValueProperty]() {
    return undefined;
  }

  [getValueProperty]() {
    return undefined;
  }

  //@ts-ignore
  [setValueProperty](value: string) {}

  get value() {
    if (!this[native_]) {
      if (this[pendingValue] !== null) {
        return this[pendingValue];
      }
      const defaultValue = this[defaultValueProperty] as any;
      return (defaultValue != null ? defaultValue() : undefined) as any;
    }

    return this[getValueProperty]() as any;
  }

  // As on the web, value is always a string, and null clears it.
  set value(value: string) {
    const text = value == null ? '' : String(value);
    // What markup gives the control is what a form reset puts back.
    if (!this[wasLoaded]) this[initialValue] = text;
    if (!this[native_]) {
      if (this[pendingValue] !== text) this._selected = undefined;
      this[pendingValue] = text;
      return;
    }
    // Setting the text it already has is a no-op, as in the DOM: writing it
    // back would move the caret, which breaks frameworks that sync `value`
    // after every keystroke (React, Vue v-model, ...).
    if (this[getValueProperty]() === text) {
      return;
    }
    this[setValueProperty](text);
    syncStates(this);
  }

  /** What code selected last: the native controls know no direction. */
  private _selected: { start: number; end: number; direction: SelectionDirection; length: number } | undefined;

  /** `<textarea>`'s selection can always be read, whatever `type` says. */
  _hasSelection(): boolean {
    return SELECTABLE.has(this.type);
  }

  private _requireSelection(member: string) {
    if (!this._hasSelection()) throw selectionError('InvalidStateError', `An input of type "${this.type}" has no ${member}`);
  }

  private _readSelection(): [number, number] {
    const native = this[native_] as any;
    // WinUI's PasswordBox tells nothing of its selection: what code selected, else the end.
    if (!native || (__WINDOWS__ && this.type === 'password')) {
      const length = (this.value ?? '').length;
      const selected = this._selected;
      return selected?.length === length ? [selected.start, selected.end] : [length, length];
    }
    if (__ANDROID__) {
      // A selection dragged backwards starts after its end.
      const [a, b] = [Math.max(0, native.getSelectionStart()), Math.max(0, native.getSelectionEnd())];
      return [Math.min(a, b), Math.max(a, b)];
    }
    if (__APPLE__) return [native.selectionStart, native.selectionEnd];
    return [native.SelectionStart ?? 0, native.SelectionEnd ?? 0];
  }

  private _writeSelection(start: number, end: number, direction: SelectionDirection) {
    const length = (this.value ?? '').length;
    end = Math.min(end, length);
    start = Math.min(start, end);
    this._selected = { start, end, direction, length };
    const native = this[native_] as any;
    if (!native) return;
    if (__ANDROID__) native.setSelection(start, end);
    else if (__APPLE__) native.selectFromTo(start, end);
    else native.Select?.(start, end);
  }

  /** In UTF-16 units; `null` for types without a selection. */
  get selectionStart(): number | null {
    return this._hasSelection() ? this._readSelection()[0] : null;
  }

  set selectionStart(value: number | null) {
    this._requireSelection('selectionStart');
    const start = toOffset(value);
    this._writeSelection(start, Math.max(start, this._readSelection()[1]), this.selectionDirection!);
  }

  get selectionEnd(): number | null {
    return this._hasSelection() ? this._readSelection()[1] : null;
  }

  set selectionEnd(value: number | null) {
    this._requireSelection('selectionEnd');
    this._writeSelection(this._readSelection()[0], toOffset(value), this.selectionDirection!);
  }

  /** `none` once the user has changed the selection. */
  get selectionDirection(): SelectionDirection | null {
    if (!this._hasSelection()) return null;
    const [start, end] = this._readSelection();
    const selected = this._selected;
    return selected && selected.start === start && selected.end === end ? selected.direction : 'none';
  }

  set selectionDirection(value: SelectionDirection | null) {
    this._requireSelection('selectionDirection');
    this._writeSelection(...this._readSelection(), toDirection(value));
  }

  setSelectionRange(start: number | null, end: number | null, direction?: SelectionDirection) {
    this._requireSelection('selection');
    this._writeSelection(toOffset(start), toOffset(end), toDirection(direction));
  }

  /** Selects all the text. */
  select() {
    if (this._hasSelection() || !TEXTLESS.has(this.type)) this._writeSelection(0, Infinity, 'none');
  }

  /** Replaces a part of the text, the selected one by default, without raising events. */
  setRangeText(replacement: string, start?: number, end?: number, mode: 'select' | 'start' | 'end' | 'preserve' = 'preserve') {
    this._requireSelection('selection');
    const text = String(replacement);
    const value = this.value ?? '';
    let [from, to] = this._readSelection();
    let first = start === undefined ? from : toOffset(start);
    let last = end === undefined ? to : toOffset(end);
    if (first > last) throw selectionError('IndexSizeError', 'The start is after the end');
    first = Math.min(first, value.length);
    last = Math.min(last, value.length);
    this.value = value.slice(0, first) + text + value.slice(last);
    const after = first + text.length;
    if (mode === 'preserve') {
      const moved = after - last;
      from = from > last ? from + moved : from > first ? first : from;
      to = to > last ? to + moved : to > first ? after : to;
    } else {
      from = mode === 'end' ? after : first;
      to = mode === 'start' ? first : after;
    }
    this._writeSelection(from, to, 'none');
  }

  // `any`: core types setNative keys as plain `symbol`, so ViewBase has a symbol index signature without `string`.
  [defaultValueState]: any = null;
  [initialValue]: any = null;
  [wasLoaded]: any = false;

  /**
   * As on the web: the initial value. It sets `value` while the field still
   * holds what `defaultValue` last put there, i.e. until the user or code
   * changes it.
   */
  get defaultValue(): string {
    return this[defaultValueState] ?? this[initialValue] ?? '';
  }

  set defaultValue(value: string) {
    const text = value == null ? '' : String(value);
    const current = this.value ?? '';
    const untouched = current === '' || current === (this[defaultValueState] ?? '');
    this[defaultValueState] = text;
    if (untouched) {
      this.value = text;
    }
  }

  initNativeView() {
    super.initNativeView();
    // The limits first: they decide which values a range takes.
    for (const name in NATIVE_ATTRIBUTES) if (!UNSET.has(this[name])) this._attributeChanged(name);
    if (this[pendingValue] !== null) {
      this[setValueProperty](this[pendingValue]);
      this[pendingValue] = null;
    }
    const selected = this._selected;
    if (selected) this._writeSelection(selected.start, selected.end, selected.direction);
  }

  /** Hands an attribute the native control reads to it. */
  _attributeChanged(name: string) {
    const native = this[native_] as any;
    const setter = NATIVE_ATTRIBUTES[name];
    if (!native || !setter) return;
    if (setter === 'Bounds') {
      const { min, max, step } = this as any;
      if (__ANDROID__) native.setBounds(min, max, step);
      else if (__APPLE__) native.setBoundsMaxStep(min, max, step);
      else native.SetBounds?.(min, max, step);
    } else if (__ANDROID__) native[`set${setter}`](this[name]);
    else if (__APPLE__) native[name] = this[name];
    else native[setter] = this[name];
  }

  onLoaded() {
    super.onLoaded();
    controlLoaded(this);
    if (!this[wasLoaded] && this.autofocus) setTimeout(() => this.isLoaded && this.focus(), 0);
    this[wasLoaded] = true;
  }

  onUnloaded() {
    controlUnloaded(this);
    super.onUnloaded();
  }

  /** What a form reset does to the control. */
  _resetValue() {
    this.value = this.defaultValue;
  }

  _ariaDefault(attribute: string): string | undefined {
    return attribute === 'aria-label' ? labelText(this) || undefined : undefined;
  }

  _labelsChanged() {
    this._hasAriaDefaults = true;
    applyAria(this, 'aria-label');
  }

  @PseudoClassHandler(...CONTROL_STATES)
  _stateHandler(subscribe: boolean) {
    watchStates(this, subscribe);
  }
}
Object.defineProperty(InputBase.prototype, uaText_, { value: true });

/** The attributes the native control reads, with the name of what sets each. */
const NATIVE_ATTRIBUTES: Record<string, string> = {
  readOnly: 'ReadOnly',
  maxLength: 'MaxLength',
  min: 'Bounds',
  max: 'Bounds',
  step: 'Bounds',
};

const UNSET = new Set<unknown>([undefined, '', false, -1]);

const toOffset = (value: any) => Math.max(0, Math.trunc(Number(value)) || 0);
const toDirection = (value: any): SelectionDirection => (value === 'forward' || value === 'backward' ? value : 'none');
const toLength = (value: any) => (value === '' || !(Number(value) >= 0) ? -1 : Math.trunc(Number(value)));

defineControl(InputBase, 'input');
defineAttribute(InputBase, 'readOnly', false, flag);
defineAttribute(InputBase, 'required', false, flag);
defineAttribute(InputBase, 'autofocus', false, flag);
// React's spelling.
Object.defineProperty(InputBase.prototype, 'autoFocus', Object.getOwnPropertyDescriptor(InputBase.prototype, 'autofocus'));
defineAttribute(InputBase, 'minLength', -1, toLength);
defineAttribute(InputBase, 'maxLength', -1, toLength);

const inputValueDescriptor = Object.getOwnPropertyDescriptor(InputBase.prototype, 'value')!;

/** Define `value` directly on a leaf control prototype so `Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value')` resolves it, matching HTMLInputElement / HTMLTextAreaElement. */
export function defineOwnValueProperty(ctor: { prototype: object }) {
  Object.defineProperty(ctor.prototype, 'value', inputValueDescriptor);
}

/** Loaded radios by `name`: checking one unchecks the others. */
const radioGroups = new Map<string, Set<InputElementBase>>();

function radioGroup(name: string): Set<InputElementBase> {
  let group = radioGroups.get(name);
  if (!group) {
    group = new Set();
    radioGroups.set(name, group);
  }
  return group;
}

/** Types a click acts on by itself: it toggles them or opens their picker. */
const CLICKED = new Set<string>(['checkbox', 'radio', 'file', 'color']);
/** Types a form reset leaves alone. */
const KEEPS_VALUE = new Set<string>(['hidden', 'button', 'submit', 'reset']);

function activateNative(control: any) {
  const native = control[native_];
  if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) native?.ActivateControl?.();
  else native?.activateControl?.();
}

/** HTMLInputElement's state beyond `value`; `<textarea>` has none of it. */
export class InputElementBase extends InputBase {
  /** A radio's group: checking it unchecks the other loaded radios with this name. */
  declare name: string;
  declare min: string;
  declare max: string;
  declare step: string;
  declare pattern: string;
  //@ts-ignore
  [pendingChecked]: boolean | null = null;
  [checkedState]: boolean = false;

  [getCheckedProperty](): boolean {
    return this[checkedState];
  }

  //@ts-ignore
  [setCheckedProperty](checked: boolean) {
    this[checkedState] = checked;
  }

  get checked(): boolean {
    if (!this[native_]) {
      return this[pendingChecked] ?? false;
    }
    return this[getCheckedProperty]();
  }

  set checked(checked: boolean) {
    const value = flag(checked);
    if (!this[wasLoaded]) this[initialChecked] = value;
    if (!this[native_]) {
      this[pendingChecked] = value;
    } else {
      this[setCheckedProperty](value);
    }
    this[syncCheckedPseudoClass]();
    syncStates(this);
  }

  [initialChecked]: any = false;

  /** The checked state a form reset puts back; it sets `checked` until the user or code changes it. */
  get defaultChecked(): boolean {
    return this[initialChecked];
  }

  set defaultChecked(value: boolean) {
    const untouched = this.checked === this[initialChecked];
    this[initialChecked] = flag(value);
    if (untouched) this.checked = this[initialChecked];
  }

  _resetValue() {
    if (isCheckable(this.type)) this.checked = this[initialChecked];
    else if (!KEEPS_VALUE.has(this.type)) super._resetValue();
  }

  /** Opens the control's picker: `file`, `color`, `date` and `<select>` have one. */
  showPicker() {
    if (!this.isEnabled || (this.readOnly && !CLICKED.has(this.type))) return;
    activateNative(this);
  }

  _clickAction() {
    if (CLICKED.has(this.type)) activateNative(this);
  }

  /** Whether any radio of the group is checked. */
  _groupChecked(): boolean {
    if (this.checked || !this.name) return this.checked;
    const form = formOf(this);
    for (const other of radioGroup(this.name)) if (other.type === 'radio' && other.checked && formOf(other) === form) return true;
    return false;
  }

  /**
   * `:checked` matches a checked checkbox or radio, as on the web. The native view reports a
   * tap through this too, so stylesheet rules like `.check:checked` follow the user.
   */
  [syncCheckedPseudoClass]() {
    const checked = isCheckable(this.type) && this.checked;
    // Code and native taps both come through here.
    if (checked && this.type === 'radio') this._uncheckOtherRadios();
    if (checked === this.cssPseudoClasses.has('checked')) return;
    if (checked) {
      this.addPseudoClass('checked');
    } else {
      this.deletePseudoClass('checked');
    }
  }

  /** Unchecks the other radios with this name in the same form, without firing `change` on them. */
  _uncheckOtherRadios() {
    if (!this.name) return;
    const form = formOf(this);
    for (const other of radioGroup(this.name)) {
      if (other !== this && other.type === 'radio' && other.checked && formOf(other) === form) other.checked = false;
    }
  }

  _onNameChanged(oldValue: string, newValue: string) {
    if (!this.isLoaded) return;
    if (oldValue) radioGroup(oldValue).delete(this);
    if (newValue) radioGroup(newValue).add(this);
    if (newValue && this.type === 'radio' && this.checked) this._uncheckOtherRadios();
  }

  onLoaded() {
    super.onLoaded();
    if (!this.name) return;
    radioGroup(this.name).add(this);
    // A checked radio that joins a group wins.
    if (this.type === 'radio' && this.checked) this._uncheckOtherRadios();
  }

  onUnloaded() {
    if (this.name) {
      const group = radioGroup(this.name);
      group.delete(this);
      if (!group.size) radioGroups.delete(this.name);
    }
    super.onUnloaded();
  }

  initNativeView() {
    super.initNativeView();
    if (this[pendingChecked] !== null) {
      this[setCheckedProperty](this[pendingChecked]);
      this[pendingChecked] = null;
    }
    this[syncCheckedPseudoClass]();
  }
}

for (const name of ['min', 'max', 'step', 'pattern']) defineAttribute(InputElementBase, name, '', String);
defineAttribute(InputElementBase, 'formNoValidate', false, flag);

export const typeProperty = new Property<InputBase, InputType>({
  name: 'type',
  defaultValue: 'text',
  // `:checked` only matches a checkbox or radio.
  valueChanged(target) {
    (target as InputElementBase)[syncCheckedPseudoClass]?.();
    if (target.isLoaded) wireControl(target);
    syncStates(target);
  },
});

typeProperty.register(InputBase);

export const nameProperty = new Property<InputElementBase, string>({
  name: 'name',
  defaultValue: '',
  valueChanged: (target, oldValue, newValue) => target._onNameChanged(oldValue, newValue),
});

nameProperty.register(InputElementBase);

export const placeholderProperty = new CoercibleProperty<InputBase, string>({
  name: 'placeholder',
  defaultValue: '',
  coerceValue: (_target, value) => (value == null ? '' : String(value)),
});

placeholderProperty.register(InputBase);

export const multipleProperty = new Property<InputBase, boolean>({
  name: 'multiple',
  defaultValue: false,
  valueConverter: booleanConverter,
});

multipleProperty.register(InputBase);

export const acceptProperty = new Property<InputBase, string>({
  name: 'accept',
  defaultValue: '*/*',
});

acceptProperty.register(InputBase);

/**
 * `appearance: none` drops a checkbox's or radio's native control, so the element draws as its
 * CSS box (background, border, border-radius) and its CSS size alone decides how big it is.
 */
export const appearanceProperty = new CssProperty<Style, InputAppearance>({
  name: 'appearance',
  cssName: 'appearance',
  defaultValue: 'auto',
  valueConverter: parseAppearance,
});

appearanceProperty.register(Style);
