import { Color, CSSType, fontInternalProperty } from '@nativescript/core';
import { placeholderColorProperty } from '@nativescript/core/ui/editable-text-base/editable-text-base-common';
import { isEnabledProperty } from '@nativescript/core/ui/core/view';
import { ViewBase, windowsFontSource } from '../common';
import { acceptProperty, appearanceProperty, defaultValueProperty, defineOwnValueProperty, getCheckedProperty, getValueProperty, InputAppearance, InputElementBase, multipleProperty, setCheckedProperty, setValueProperty, placeholderProperty, syncCheckedPseudoClass, typeProperty } from './common';
import { masonDelegate, masonEngine } from '../panel-helpers';
import { toCamelCase } from '../css-shorthands';
import { style_, isMasonView_, native_ } from '../symbols';
import { Tree } from '../tree';
import { InputType } from '..';
import { Style } from '../style';
import { BUTTON_STYLE, CONTROL_BORDER, controlStyle, isPreflightReset } from '../ua-styles';

function typeToInt(t: InputType): number {
  switch (t) {
    case 'text':
      return 0;
    case 'button':
      return 1;
    case 'checkbox':
      return 2;
    case 'email':
      return 3;
    case 'password':
      return 4;
    case 'date':
      return 5;
    case 'radio':
      return 6;
    case 'number':
      return 7;
    case 'range':
      return 8;
    case 'tel':
      return 9;
    case 'url':
      return 10;
    case 'color':
      return 11;
    case 'file':
      return 12;
    case 'submit':
      return 13;
    case 'search':
      return 14;
    case 'time':
      return 15;
    case 'datetime-local':
      return 16;
    case 'month':
      return 17;
    case 'week':
      return 18;
    case 'reset':
      return 19;
    case 'hidden':
      return 20;
    case 'select' as InputType:
      return 21;
    default:
      return 0;
  }
}

type UaKind = 'field' | 'button' | 'swatch' | 'bare';

function uaKind(type: InputType): UaKind {
  switch (type) {
    case 'text':
    case 'email':
    case 'password':
    case 'tel':
    case 'url':
    case 'number':
    case 'search':
    case 'datetime-local':
    case 'month':
    case 'week':
    case 'select' as InputType:
      return 'field';
    case 'button':
    case 'submit':
    case 'reset':
      return 'button';
    case 'color':
      return 'swatch';
    default:
      return 'bare';
  }
}

const UA_STYLES: Record<UaKind, Record<string, string | number>> = {
  field: controlStyle(1, 2, CONTROL_BORDER, 4, 'transparent', 'start'),
  button: BUTTON_STYLE,
  swatch: controlStyle(5, 4, CONTROL_BORDER, 4, '#efefef', 'center'),
  bare: controlStyle(0, 0, 'none', 0, 'transparent', 'start'),
};

function sameStyleValue(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (a instanceof Color && b instanceof Color) return a.argb === b.argb;
  return !!a && !!b && typeof a === 'object' && typeof b === 'object' && JSON.stringify(a) === JSON.stringify(b);
}

@CSSType('input')
export class Input extends InputElementBase {
  [style_];
  constructor() {
    super();
    this[isMasonView_] = true;
    this.applyUaStyle('text');
  }

  get _view(): NativeScript.Mason.Input {
    if (!this[native_]) {
      const view = Tree.instance.createInputView() as never as NativeScript.Mason.Input;
      view.Type = typeToInt(this.type);
      this[native_] = view as never;
    }
    return this[native_] as never as NativeScript.Mason.Input;
  }

  // @ts-ignore
  get windows() {
    return this._view;
  }

  get _styleHelper(): Style {
    if (this[style_] === undefined) {
      this[style_] = Style.fromView(this as never, this._view);
    }
    return this[style_];
  }

  createNativeView() {
    return this._view;
  }

  private _uaKind: UaKind = null;
  // What each UA default resolved to when written, to tell it apart from author CSS later.
  private _uaValues: Record<string, unknown> = {};

  private applyUaStyle(type: InputType) {
    const kind = uaKind(type);
    if (kind === this._uaKind) return;
    this._uaKind = kind;
    const style = this.style as unknown as Record<string, unknown>;
    const declarations = UA_STYLES[kind];
    for (const property in declarations) {
      if (isPreflightReset(property)) continue;
      const key = toCamelCase(property);
      // The type can change after the stylesheet has applied (the native view is set up after
      // it), and a stylesheet's value must outlive the UA default it replaced.
      if (property in this._uaValues && this._uaValues[property] !== undefined && !sameStyleValue(style[key], this._uaValues[property])) continue;
      style[`css:${property}`] = declarations[property];
      this._uaValues[property] = style[key];
    }
  }

  [typeProperty.setNative](value: InputType) {
    this.applyUaStyle(value);
    if (this._view) this._view.Type = typeToInt(value);
  }

  [appearanceProperty.setNative](value: InputAppearance) {
    if (this._view) this._view.AppearanceNone = value === 'none';
  }

  private _changeListener: any;
  private _changeId = 0;

  initNativeView() {
    super.initNativeView();
    // A tap changes the checked state natively and reports it as `change`; held weakly so the
    // listener doesn't keep the owner alive.
    const view = this._view;
    if (!view || typeof masonEngine().AddEventListener !== 'function') return;
    const ref = new WeakRef(this);
    this._changeListener = masonDelegate('NativeScript.Mason.EventListener', () => {
      ref.deref()?.[syncCheckedPseudoClass]();
    });
    this._changeId = masonEngine().AddEventListener(view, 'change', this._changeListener);
  }

  disposeNativeView() {
    if (this._changeId) masonEngine().RemoveEventListener(this._view, 'change', this._changeId);
    this._changeId = 0;
    this._changeListener = undefined;
    super.disposeNativeView();
  }

  [getCheckedProperty]() {
    return this._view.Checked;
  }

  [setCheckedProperty](checked: boolean) {
    this._view.Checked = checked;
  }

  [placeholderColorProperty.setNative](value: Color) {
    if (value instanceof Color) this._view.SetPlaceholderColor(value.argb >>> 0);
    else this._view.ClearPlaceholderColor();
  }

  [placeholderProperty.setNative](value) {
    if (this._view) this._view.Placeholder = value ?? '';
  }

  [multipleProperty.setNative](value) {
    if (this._view) this._view.Multiple = !!value;
  }

  [isEnabledProperty.setNative](value: boolean) {
    masonEngine().SetDisabled?.(this._view, !value);
  }

  [acceptProperty.setNative](value) {
    if (this._view) this._view.Accept = value ?? '';
  }

  [defaultValueProperty]() {
    return '';
  }

  [getValueProperty]() {
    const value = this._view?.Value ?? '';
    // What a checked box submits unless it's given a value.
    return !value && (this.type === 'checkbox' || this.type === 'radio') ? 'on' : value;
  }

  [setValueProperty](value) {
    if (this._view) this._view.Value = value ?? '';
  }

  [fontInternalProperty.setNative](value: any) {
    this._view?.SetFontFamily(windowsFontSource(value));
  }

  get valueAsNumber(): number {
    const value = this.value ?? '';
    switch ((this as any).type as InputType) {
      case 'number':
      case 'range':
        return value === '' ? NaN : Number(value);
      case 'date':
        return value ? Date.parse(`${value}T00:00:00Z`) : NaN;
      case 'time': {
        const m = /^(\d{2}):(\d{2})/.exec(value);
        return m ? (Number(m[1]) * 60 + Number(m[2])) * 60000 : NaN;
      }
      default:
        return NaN;
    }
  }

  set valueAsNumber(value: number) {
    const valid = typeof value === 'number' && Number.isFinite(value);
    switch ((this as any).type as InputType) {
      case 'number':
      case 'range':
        this.value = valid ? String(value) : '';
        break;
      case 'date':
        this.value = valid ? new Date(value).toISOString().slice(0, 10) : '';
        break;
      case 'time': {
        if (!valid) {
          this.value = '';
          break;
        }
        const minutes = Math.floor(value / 60000) % 1440;
        this.value = `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`;
        break;
      }
    }
  }

  get valueAsDate(): Date | null {
    const type = (this as any).type as InputType;
    if (type !== 'date' && type !== 'time') return null;
    const n = this.valueAsNumber;
    return Number.isNaN(n) ? null : new Date(n);
  }

  set valueAsDate(value: Date | null) {
    this.valueAsNumber = value ? value.getTime() : NaN;
  }
}

defineOwnValueProperty(Input);
