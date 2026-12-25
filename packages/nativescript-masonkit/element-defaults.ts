import { applyAllNativeSetters } from '@nativescript/core/ui/core/properties';
import { displayDensity } from './display-density';
import type { Style as MasonStyle } from './style';
import { hasStyleDefault } from './style';
import { inlineNative_, isMasonView_, logicallySet_, uaText_ } from './symbols';

/** What a new element of a type starts with: its user-agent style. */
export interface ElementDefaults {
  bytes: Uint8Array;
  fontFamily?: string;
}

interface CachedDefaults {
  preflight: boolean;
  density: number;
  type: unknown;
  defaults: ElementDefaults | undefined;
}

type MasonElement = any;

const cache = new WeakMap<object, CachedDefaults>();
let creating = false;
let bypassed = false;

function typeOf(view: MasonElement): unknown {
  return view._type ?? view.type;
}

function createDefaults(view: MasonElement): ElementDefaults | undefined {
  creating = true;
  try {
    // A subclass's constructor may need arguments: fall back to the element it extends.
    for (let proto = Object.getPrototypeOf(view); proto?._isMasonElement; proto = Object.getPrototypeOf(proto)) {
      try {
        const element = new proto.constructor(view._type);
        if (view._type === undefined && view.type !== undefined) element.type = view.type;
        applyAllNativeSetters(element);
        return (element._styleHelper as MasonStyle).elementDefaults();
      } catch (_) {}
    }
    return undefined;
  } finally {
    creating = false;
  }
}

function defaultsOf(view: MasonElement): ElementDefaults | undefined {
  const ctor = view.constructor;
  const preflight = !!ctor.preflight;
  const density = displayDensity();
  const type = typeOf(view);
  let entry = cache.get(ctor);
  if (!entry || entry.preflight !== preflight || entry.density !== density || entry.type !== type) {
    entry = { preflight, density, type, defaults: createDefaults(view) };
    cache.set(ctor, entry);
  }
  return entry.defaults;
}

/**
 * Puts a property no rule sets any more back to what the element started with. The user agent's
 * own text styles (a heading's weight, a button's alignment) also win over an inherited value.
 */
export function restoreDefault(view: MasonElement, name: string, source: number | undefined): void {
  if (creating || !view?.[isMasonView_] || view[inlineNative_]?.has(name) || view[logicallySet_]?.has(name)) return;
  if (source === 1 ? !view[uaText_] : source) return;
  const defaults = defaultsOf(view);
  if (defaults) (view._styleHelper as MasonStyle)?.restoreDefault(name, defaults, !!source);
}

/** Runs [show] with every value it sets kept, set by a rule or not. */
export function withoutDefaults(show: () => void): void {
  bypassed = true;
  try {
    show();
  } finally {
    bypassed = false;
  }
}

/** Wraps a view's native setters so an unset property goes back to the element's default. */
export function restoreDefaultsIn(proto: any, properties: ReadonlyArray<{ name: string; setNative: symbol; sourceKey?: symbol; isSet(style: unknown): boolean }>): void {
  for (const property of properties) {
    const { name, sourceKey } = property;
    if (!hasStyleDefault(name) || !Object.prototype.hasOwnProperty.call(proto, property.setNative)) continue;
    const setNative = proto[property.setNative];
    proto[property.setNative] = function (value: unknown) {
      setNative.call(this, value);
      const style = this.style;
      if (!style || bypassed) return;
      // An animatable property keeps no source.
      const source = sourceKey ? style[sourceKey] : +property.isSet(style) * 2;
      if (!source || source === 1) restoreDefault(this, name, source);
    };
  }
}

/** The same for a property applied in `valueChanged`. */
export function restoringDefault<T extends { name: string; valueChanged?: (...args: any[]) => void }>(options: T, property: () => { setNative: symbol; sourceKey: symbol }): T {
  const { name, valueChanged } = options;
  if (!valueChanged || !hasStyleDefault(name)) return options;
  return {
    ...options,
    valueChanged(target: any, oldValue: unknown, newValue: unknown) {
      valueChanged(target, oldValue, newValue);
      const { setNative, sourceKey } = property();
      const source = target[sourceKey];
      if (source && source !== 1) return;
      const ref = target.viewRef;
      const view = ref ? (__ANDROID__ ? ref.get() : ref.deref()) : undefined;
      if (view && !view[setNative]) restoreDefault(view, name, source);
    },
  };
}
