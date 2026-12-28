import { getViewById } from '@nativescript/core/ui/core/view-base';
import { validityOf, validationMessageOf, NO_ERRORS, type ValidityState } from './form-validity';
import { text_, textNode_ } from './symbols';

/** What each class is to a form; set on prototypes. */
export const formPart_ = Symbol('form:part');
export type FormPart = 'form' | 'fieldset' | 'legend' | 'label' | 'button' | 'input' | 'textarea' | 'select';

const actions_ = Symbol('event:defaultActions');
const disabled_ = Symbol('form:disabled');
const byFieldset_ = Symbol('form:disabledByFieldset');
const ownDisabled_ = Symbol('form:ownDisabled');
const formId_ = Symbol('form:id');
const wired_ = Symbol('form:wired');
const custom_ = Symbol('form:customValidity');
const watched_ = Symbol('form:watchedStates');
const interacted_ = Symbol('form:interacted');
const labels_ = Symbol('form:labels');
const control_ = Symbol('form:labelledControl');

/** Controls outside their form that name it with `form="id"`. */
const outsiders = new Set<any>();
/** Loaded labels that name their control with `for="id"`. */
const labelsById = new Set<any>();

/** An HTML boolean attribute: on when present, however it's written. */
export function flag(value: unknown): boolean {
  return value === '' || (value !== 'false' && !!value);
}

/**
 * Fires an event from code on `view` and, when it bubbles, on its ancestors. The default actions
 * its listeners queued run before this returns, unless one prevented them.
 */
export function fireEvent(view: any, type: string, init: Record<string, unknown> = {}, { bubbles = true, cancelable = false } = {}): any {
  let prevented = false;
  let stopped = false;
  const event: any = {
    ...init,
    type,
    eventName: type,
    target: view,
    // Every ancestor is notified here, so nothing should bubble it again.
    bubbles: false,
    cancelable,
    timeStamp: Date.now(),
    [actions_]: [],
    get defaultPrevented() {
      return prevented;
    },
    preventDefault() {
      if (cancelable) prevented = true;
    },
    stopPropagation() {
      stopped = true;
    },
    stopImmediatePropagation() {
      stopped = true;
    },
  };
  for (let at = view; at && !stopped; at = bubbles ? at.parent : null) {
    if (!at.hasListeners?.(type)) continue;
    event.object = event.currentTarget = at;
    at.notify(event);
  }
  if (!prevented) for (const act of event[actions_]) act();
  return event;
}

/** Runs `act` once every listener has seen the event, unless one of them prevented it. */
export function defaultAction(event: any, act: () => void) {
  if (event[actions_]) {
    event[actions_].push(act);
    return;
  }
  // Native code calls the listeners one by one; the last has run by the next turn.
  setTimeout(() => {
    if (!event.defaultPrevented) act();
  }, 0);
}

function isPart(view: any, ...parts: FormPart[]): boolean {
  return parts.includes(view?.[formPart_]);
}

export function isControl(view: any): boolean {
  return isPart(view, 'button', 'input', 'textarea', 'select');
}

function closest(view: any, part: FormPart): any {
  for (let at = view?.parent; at; at = at.parent) if (isPart(at, part)) return at;
  return null;
}

export function byId(view: any, id: string): any {
  let root = view;
  while (root.parent) root = root.parent;
  return getViewById(root, id) ?? null;
}

/** Visits the views under `view` in document order; `visit` returns false to skip a view's children. */
function walk(view: any, visit: (child: any) => unknown) {
  view.eachChild?.((child: any) => {
    if (visit(child) !== false) walk(child, visit);
    return true;
  });
}

export function formOf(control: any): any {
  const id = control[formId_];
  if (!id) return closest(control, 'form');
  const form = byId(control, id);
  return isPart(form, 'form') ? form : null;
}

/** The controls of a form: those inside it, then those that name it. */
export function controlsOf(form: any): any[] {
  const found: any[] = [];
  walk(form, (child) => {
    if (isControl(child) && formOf(child) === form) found.push(child);
  });
  for (const control of outsiders) if (!found.includes(control) && formOf(control) === form) found.push(control);
  return found;
}

/** What a button does to its form when it's clicked. */
function submitterType(control: any): 'submit' | 'reset' | '' {
  const type = control.type;
  if (type === 'submit' || type === 'reset') return type;
  return '';
}

const TEXT_TYPES = new Set(['text', 'email', 'password', 'number', 'tel', 'url', 'search', 'date', 'time', 'datetime-local', 'month', 'week']);

function isTextField(control: any): boolean {
  return isPart(control, 'input') && TEXT_TYPES.has(control.type);
}

function onSubmitterClick(event: any) {
  const control = event.currentTarget;
  const type = submitterType(control);
  if (!type || !control.isEnabled) return;
  defaultAction(event, () => {
    const form = formOf(control);
    if (type === 'submit') form?.requestSubmit(control);
    else form?.reset();
  });
}

function onFieldKey(event: any) {
  const control = event.currentTarget;
  if (event.key !== 'Enter' || !isTextField(control)) return;
  defaultAction(event, () => submitFrom(control));
}

/** Enter in a text field clicks the form's submit button, or submits a form with a single field. */
function submitFrom(control: any) {
  const form = formOf(control);
  if (!form) return;
  const controls = controlsOf(form);
  const button = controls.find((c) => submitterType(c) === 'submit');
  if (button) button.click();
  else if (controls.filter(isTextField).length === 1) form.requestSubmit();
}

/** Listens for what submits or resets the control's form. */
export function wireControl(control: any) {
  if (control[wired_] || !(submitterType(control) || isTextField(control)) || !formOf(control)) return;
  control[wired_] = true;
  // Both, since an input's type can change.
  control.addEventListener('click', onSubmitterClick);
  if (isPart(control, 'input')) control.addEventListener('keydown', onFieldKey);
}

export function controlLoaded(control: any) {
  if (control[formId_]) outsiders.add(control);
  syncDisabled(control);
  wireControl(control);
  const label = closest(control, 'label');
  if (label) connectLabel(label);
  if (!control.id) return;
  for (const label of labelsById) if (label.htmlFor === control.id) connectLabel(label);
}

export function controlUnloaded(control: any) {
  outsiders.delete(control);
}

/** Whether a disabled `<fieldset>` holds the control, outside its first `<legend>`. */
function disabledByFieldset(control: any): boolean {
  let legend: any = null;
  for (let at = control.parent; at; at = at.parent) {
    if (isPart(at, 'legend')) legend = at;
    if (isPart(at, 'fieldset') && at.disabled) {
      let first: any = null;
      at.eachChild((child: any) => {
        if (!first && isPart(child, 'legend')) first = child;
        return true;
      });
      if (!legend || legend !== first) return true;
    }
  }
  return false;
}

function syncDisabled(control: any) {
  const was = !!control[byFieldset_];
  const byFieldset = disabledByFieldset(control);
  control[byFieldset_] = byFieldset;
  if (!was && byFieldset && control[disabled_] === undefined) control[ownDisabled_] = !control.isEnabled;
  // `isEnabled` alone rules until `disabled` or a `<fieldset>` has a say.
  if (control[disabled_] === undefined && !byFieldset && !was) return;
  const own = control[disabled_] ?? control[ownDisabled_] ?? false;
  if (!byFieldset) control[ownDisabled_] = undefined;
  control.isEnabled = !(own || byFieldset);
  syncStates(control);
}

export function fieldsetDisabled(fieldset: any) {
  walk(fieldset, (child) => {
    if (isControl(child)) syncDisabled(child);
  });
}

/** A property holding an HTML attribute, under its DOM name and, when that differs, its HTML one. */
export function defineAttribute<T>(ctor: { prototype: any }, name: string, fallback: T, parse: (value: any) => T) {
  const key = Symbol(name);
  const descriptor: PropertyDescriptor & ThisType<any> = {
    configurable: true,
    enumerable: true,
    get() {
      return this[key] ?? fallback;
    },
    set(value) {
      const next = value == null ? fallback : parse(value);
      if (next === this[name]) return;
      this[key] = next;
      this._attributeChanged?.(name);
      syncStates(this);
    },
  };
  Object.defineProperty(ctor.prototype, name, descriptor);
  if (name !== name.toLowerCase()) Object.defineProperty(ctor.prototype, name.toLowerCase(), descriptor);
}

function message(control: any): string {
  return validationMessageOf(control, control.validity, control[custom_] ?? '');
}

/** `required`, `disabled` and the rest of what HTML gives every control. */
export function defineControl(ctor: { prototype: any }, part: FormPart) {
  const accessors: Record<string, PropertyDescriptor & ThisType<any>> = {
    disabled: {
      get() {
        return this[disabled_] ?? (this[ownDisabled_] ?? (!this.isEnabled && !this[byFieldset_]));
      },
      set(value) {
        this[disabled_] = flag(value);
        syncDisabled(this);
      },
    },
    /** The form the control belongs to; set to an id to join a form elsewhere on the page. */
    form: {
      get() {
        return formOf(this);
      },
      set(id) {
        this[formId_] = id ? String(id) : undefined;
        if (!this[formId_]) outsiders.delete(this);
        else if (this.isLoaded) controlLoaded(this);
      },
    },
    willValidate: {
      get() {
        if (part === 'button') return false;
        return this.isEnabled !== false && !this.readOnly && !['hidden', 'button', 'reset', 'submit'].includes(this.type);
      },
    },
    validity: {
      get(): ValidityState {
        return this.willValidate ? validityOf(this, this[custom_] ?? '') : NO_ERRORS;
      },
    },
    validationMessage: {
      get() {
        return message(this);
      },
    },
  };
  for (const name in accessors) Object.defineProperty(ctor.prototype, name, { configurable: true, enumerable: true, ...accessors[name] });
  Object.assign(ctor.prototype, {
    [formPart_]: part,
    setCustomValidity(this: any, text: string) {
      this[custom_] = text == null ? '' : String(text);
      syncStates(this);
    },
    checkValidity(this: any): boolean {
      return validateControl(this).valid;
    },
    reportValidity(this: any): boolean {
      const { valid, canceled } = validateControl(this);
      if (!valid && !canceled) this.focus();
      return valid;
    },
  });
}

function validateControl(control: any): { valid: boolean; canceled: boolean } {
  if (control.validity.valid) return { valid: true, canceled: false };
  control[interacted_] = true;
  syncStates(control);
  const event = fireEvent(control, 'invalid', {}, { bubbles: false, cancelable: true });
  return { valid: false, canceled: !!event.defaultPrevented };
}

/** Checks every control; with `report`, focuses the first that fails unless its `invalid` event was prevented. */
export function validateForm(form: any, report: boolean): boolean {
  let valid = true;
  let focusTarget: any = null;
  for (const control of controlsOf(form)) {
    const result = validateControl(control);
    if (result.valid) continue;
    valid = false;
    if (report && !focusTarget && !result.canceled) focusTarget = control;
  }
  focusTarget?.focus();
  return valid;
}

/** The pseudo-classes that follow what a control holds, for the rules that use them. */
export const CONTROL_STATES = ['valid', 'invalid', 'user-valid', 'user-invalid', 'placeholder-shown', 'required', 'optional', 'read-only', 'read-write'];

function onEdit(event: any) {
  const control = event.currentTarget ?? event.object;
  if (event.type !== 'input') control[interacted_] = true;
  syncStates(control);
}

export function watchStates(control: any, on: boolean) {
  if (!!control[watched_] === on) return;
  control[watched_] = on;
  for (const type of ['input', 'change', 'blur']) {
    if (on) control.addEventListener(type, onEdit);
    else control.removeEventListener(type, onEdit);
  }
  if (on) syncStates(control);
}

export function syncStates(control: any) {
  if (!control[watched_]) return;
  const checked = control.willValidate;
  const valid = checked && control.validity.valid;
  const user = !!control[interacted_];
  const states: Record<string, boolean> = {
    valid,
    invalid: checked && !valid,
    'user-valid': valid && user,
    'user-invalid': checked && !valid && user,
    'placeholder-shown': !!control.placeholder && !control.value,
    required: !!control.required,
    optional: !control.required,
    'read-only': !!control.readOnly || !control.isEnabled,
    'read-write': !control.readOnly && !!control.isEnabled,
  };
  for (const state in states) {
    if (states[state] === control.cssPseudoClasses.has(state)) continue;
    if (states[state]) control.addPseudoClass(state);
    else control.deletePseudoClass(state);
  }
}

export function resetControl(control: any) {
  control[interacted_] = false;
  control._resetValue?.();
  syncStates(control);
}

/** The name and value of each control, as a submission sends them. */
export function entriesOf(form: any, submitter?: any): [string, string][] {
  const entries: [string, string][] = [];
  for (const control of controlsOf(form)) {
    const { name, type } = control;
    if (!name || !control.isEnabled) continue;
    if (isPart(control, 'button') || type === 'button' || type === 'submit' || type === 'reset') {
      if (control === submitter) entries.push([name, control.value ?? '']);
      continue;
    }
    if ((type === 'checkbox' || type === 'radio') && !control.checked) continue;
    if (isPart(control, 'select') && control.selectedIndex < 0) continue;
    entries.push([name, control.value ?? '']);
  }
  return entries;
}

/** The control a `<label>` is for: the one its `for` names, or the first inside it. */
export function labelledControl(label: any): any {
  if (label.htmlFor) {
    const named = byId(label, label.htmlFor);
    return isControl(named) && named.type !== 'hidden' ? named : null;
  }
  let found: any = null;
  walk(label, (child) => {
    if (!found && isControl(child) && child.type !== 'hidden') found = child;
    return !found;
  });
  return found;
}

/** Whether what was clicked inside a label takes the click for itself. */
function takesClick(label: any, target: any): boolean {
  for (let at = target; at && at !== label; at = at.parent) {
    if (isControl(at) || at.href || isPart(at, 'label')) return true;
  }
  return false;
}

function onLabelClick(event: any) {
  const label = event.currentTarget;
  if (takesClick(label, event.target)) return;
  defaultAction(event, () => {
    const control = labelledControl(label);
    if (!control || !control.isEnabled) return;
    if (isPart(control, 'textarea') || isTextField(control)) control.focus();
    else if (isPart(control, 'select')) control._labelClicked();
    else control.click();
  });
}

/** Listens for clicks on a loaded label that has a control, and names the control after it. */
export function connectLabel(label: any) {
  if (label.htmlFor) labelsById.add(label);
  else labelsById.delete(label);
  const control = labelledControl(label);
  if (control === label[control_]) return;
  disconnectLabel(label, false);
  if (!control) return;
  label[control_] = control;
  (control[labels_] ??= new Set()).add(label);
  control._labelsChanged?.();
  if (label[wired_]) return;
  label[wired_] = true;
  label.addEventListener('click', onLabelClick);
}

export function disconnectLabel(label: any, unloaded = true) {
  if (unloaded) labelsById.delete(label);
  const control = label[control_];
  if (!control) return;
  label[control_] = undefined;
  control[labels_].delete(label);
  control._labelsChanged?.();
}

/** The text in a view's runs and elements, as the DOM's `textContent` reads it. */
export function textOf(view: any): string {
  let out = '';
  for (const child of view._children ?? []) {
    if (!child || isControl(child)) continue;
    if (child._children) out += textOf(child);
    else {
      const raw = child[textNode_]?.__raw__;
      out += raw?.data ?? raw?.text ?? child[text_] ?? child.data ?? child.text ?? '';
    }
  }
  return out;
}

/** What the control's labels say, for screen readers. */
export function labelText(control: any): string {
  return [...(control[labels_] ?? [])]
    .map((label) => textOf(label).replace(/\s+/g, ' ').trim())
    .filter(Boolean)
    .join(' ');
}
