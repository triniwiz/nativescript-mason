import { unsetValue } from '@nativescript/core';
import { masonEngine } from './panel-helpers';
import { aria_, native_, title_ } from './symbols';

/** The attribute for each of the DOM's properties. */
export const ARIA_ATTRIBUTES = {
  role: 'role',
  ariaAtomic: 'aria-atomic',
  ariaBusy: 'aria-busy',
  ariaChecked: 'aria-checked',
  ariaDescription: 'aria-description',
  ariaDisabled: 'aria-disabled',
  ariaExpanded: 'aria-expanded',
  ariaHasPopup: 'aria-haspopup',
  ariaHidden: 'aria-hidden',
  ariaInvalid: 'aria-invalid',
  ariaKeyShortcuts: 'aria-keyshortcuts',
  ariaLabel: 'aria-label',
  ariaLevel: 'aria-level',
  ariaLive: 'aria-live',
  ariaModal: 'aria-modal',
  ariaMultiSelectable: 'aria-multiselectable',
  ariaOrientation: 'aria-orientation',
  ariaPosInSet: 'aria-posinset',
  ariaPressed: 'aria-pressed',
  ariaReadOnly: 'aria-readonly',
  ariaRequired: 'aria-required',
  ariaRoleDescription: 'aria-roledescription',
  ariaSelected: 'aria-selected',
  ariaSetSize: 'aria-setsize',
  ariaValueMax: 'aria-valuemax',
  ariaValueMin: 'aria-valuemin',
  ariaValueNow: 'aria-valuenow',
  ariaValueText: 'aria-valuetext',
};

type AriaProperties = { [K in keyof typeof ARIA_ATTRIBUTES]: string | null };

/** Each `aria-*` attribute under its DOM name; `aria-label` and so on work as well. */
export interface AriaAttributes extends AriaProperties {
  /**
   * What the element is for screen readers, as ARIA's `role`: `button`, `tab`, `alert` and so on.
   * On the desktop tags such as `<h1>`, `<nav>`, `<ul>` and `<a href>` have theirs already.
   */
  role: string | null;
}

/** Core's `accessibilityRole` for the ARIA roles that have one. */
const CORE_ROLES: Record<string, string> = {
  button: 'button',
  checkbox: 'checkbox',
  heading: 'header',
  image: 'image',
  img: 'image',
  link: 'link',
  menuitem: 'button',
  menuitemcheckbox: 'checkbox',
  menuitemradio: 'radioButton',
  progressbar: 'progressBar',
  radio: 'radioButton',
  searchbox: 'search',
  slider: 'adjustable',
  spinbutton: 'spinButton',
  switch: 'switch',
  tab: 'button',
};

const FROM_TAG = ['role', 'aria-level', 'aria-label'];
const FROM_ROLE = ['aria-valuemin', 'aria-valuemax', 'aria-level'];
const RANGES = new Set(['meter', 'progressbar', 'scrollbar', 'slider']);

interface AriaState {
  values: Record<string, string>;
  /** The core properties written for them. */
  core: Set<string>;
}

function ownValue(view: any, attribute: string): string | undefined {
  return (view[aria_] as AriaState | undefined)?.values[attribute];
}

/** The attribute as set, or what the element has without it. */
function effective(view: any, attribute: string): string {
  const own = ownValue(view, attribute);
  if (own !== undefined) return own;
  if (attribute === 'aria-valuemin' || attribute === 'aria-valuemax') {
    return RANGES.has(ownValue(view, 'role') ?? '') ? (attribute === 'aria-valuemin' ? '0' : '100') : '';
  }
  if (attribute === 'aria-description' && !__WINDOWS__ && !__LINUX__ && !__HARMONYOS__) return view[title_] ?? '';
  // A heading's level goes with the role: `<h2 role="button">` has none.
  if (attribute === 'aria-level' && (ownValue(view, 'role') ?? 'heading') !== 'heading') return '';
  return view._ariaDefault(attribute) ?? '';
}

function writeCore(view: any, state: AriaState, property: string, value: unknown): void {
  if (value === undefined && !state.core.has(property)) return;
  if (value === undefined) state.core.delete(property);
  else state.core.add(property);
  view[property] = value === undefined ? unsetValue : value;
}

function applyCore(view: any, state: AriaState): void {
  const get = (name: string) => effective(view, name) || undefined;
  const role = get('role');
  const coreRole = role && CORE_ROLES[role];
  const checked = get('aria-checked');
  const on = get('aria-selected') === 'true' || get('aria-pressed') === 'true';
  let value: string | undefined;
  if (get('aria-disabled') === 'true') value = 'disabled';
  else if (checked === 'true') value = 'checked';
  else if (checked === 'false') value = 'unchecked';
  else if (on) value = 'selected';
  writeCore(view, state, 'accessible', coreRole ? true : role === 'none' || role === 'presentation' ? false : undefined);
  writeCore(view, state, 'accessibilityRole', coreRole);
  writeCore(view, state, 'accessibilityState', value);
  writeCore(view, state, 'accessibilityLabel', get('aria-label'));
  writeCore(view, state, 'accessibilityHint', get('aria-description'));
  writeCore(view, state, 'accessibilityValue', get('aria-valuetext') ?? get('aria-valuenow'));
  writeCore(view, state, 'accessibilityLiveRegion', get('aria-live') === 'off' ? 'none' : get('aria-live'));
  writeCore(view, state, 'accessibilityHidden', get('aria-hidden') === 'true' ? true : undefined);
}

export function applyAria(view: any, attribute: string): void {
  if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
    if (view[native_]) masonEngine().SetAria?.(view[native_], attribute, effective(view, attribute));
  } else applyCore(view, (view[aria_] ??= { values: {}, core: new Set() }));
}

/** For a new native view: what was set before it existed, and on the desktop its tag's role. */
export function applyAllAria(view: any): void {
  if (!__WINDOWS__ && !__LINUX__ && !__HARMONYOS__) return;
  const own = (view[aria_] as AriaState | undefined)?.values ?? {};
  if (view._hasAriaDefaults) {
    for (const name of FROM_TAG) if (own[name] === undefined && effective(view, name)) applyAria(view, name);
  }
  for (const name in own) applyAria(view, name);
}

export function setAria(view: any, attribute: string, value: unknown): void {
  const state: AriaState = (view[aria_] ??= { values: {}, core: new Set() });
  if (value === undefined || value === null) delete state.values[attribute];
  else state.values[attribute] = String(value).trim();
  applyAria(view, attribute);
  if (!__WINDOWS__ && !__LINUX__ && !__HARMONYOS__) return;
  if (attribute === 'role') {
    for (const name of FROM_ROLE) if (state.values[name] === undefined) applyAria(view, name);
  } else if (attribute === 'aria-label' && state.values.role === undefined && view._hasAriaDefaults) {
    applyAria(view, 'role');
  }
}

/** Defines `role`, `ariaLabel` and so on with their attribute names (`aria-label`) beside them. */
export function defineAria(prototype: any): void {
  for (const property in ARIA_ATTRIBUTES) {
    const attribute = ARIA_ATTRIBUTES[property];
    const descriptor: PropertyDescriptor = {
      configurable: true,
      enumerable: true,
      get() {
        return ownValue(this, attribute) ?? null;
      },
      set(value: unknown) {
        setAria(this, attribute, value);
      },
    };
    Object.defineProperty(prototype, property, descriptor);
    if (attribute !== property) Object.defineProperty(prototype, attribute, descriptor);
  }
}
