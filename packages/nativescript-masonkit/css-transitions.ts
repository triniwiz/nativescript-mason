import './core-host';
import { CssProperty, InheritedCssProperty, letterSpacingProperty, lineHeightProperty, ShorthandProperty, Style, textShadowProperty, unsetValue } from '@nativescript/core';
import { backgroundColorProperty, borderBottomColorProperty, borderBottomLeftRadiusProperty, borderBottomRightRadiusProperty, borderBottomWidthProperty, borderLeftColorProperty, borderLeftWidthProperty, borderRightColorProperty, borderRightWidthProperty, borderTopColorProperty, borderTopLeftRadiusProperty, borderTopRightRadiusProperty, borderTopWidthProperty, colorProperty, fontSizeProperty, heightProperty, marginBottomProperty, marginLeftProperty, marginRightProperty, marginTopProperty, minHeightProperty, minWidthProperty, opacityProperty, paddingBottomProperty, paddingLeftProperty, paddingRightProperty, paddingTopProperty, visibilityProperty, widthProperty } from '@nativescript/core/ui/styling/style-properties';
import { flexGrowProperty, flexShrinkProperty } from '@nativescript/core/ui/layouts/flexbox-layout';
import { nextFrame } from './css-keyframes';
import { type Mix } from './css-interpolate';
import {
  DEFAULT_TRANSITION_EASING,
  mixValues,
  parseEasing,
  parseTransitionTime as parseTime,
  sameTransitionValue as same,
  splitTransition,
  transitionListOf as listOf,
  type TransitionKind as Kind,
  type TransitionTiming as Timing,
} from '@triniwiz/mason-core/css-transition-engine';
import { backdropFilterProperty, backgroundPositionProperty, backgroundSizeProperty, bottomProperty, caretColorProperty, clipPathProperty, columnGapProperty, filterProperty, flexBasisProperty, boxShadowProperty, leftProperty, maskPositionProperty, maskSizeProperty, masonRawDeclaration, maxHeightProperty, maxWidthProperty, objectPositionProperty, outlineColorProperty, outlineOffsetProperty, outlineWidthProperty, perspectiveOriginProperty, perspectiveProperty, rightProperty, rowGapProperty, splitLocalShorthand, textDecorationColorProperty, textDecorationThicknessProperty, textIndentProperty, topProperty, transformOriginProperty, transformProperty, wordSpacingProperty } from './properties';
import { restoreDefault, withoutDefaults } from './element-defaults';
import { isMasonView_ } from './symbols';

export { mixValues, parseEasing, splitTransition };

/**
 * CSS transitions. A view whose style has a transition gets accessors that see its animatable
 * properties change. The cascade keeps the new value; the values in between go straight to the
 * native setters, every frame, from one clock shared by all views.
 */

interface StyleProperty {
  name: string;
  cssName: string;
  cssLocalName: string;
  setNative: symbol;
  sourceKey?: symbol;
  defaultValueKey: symbol;
  defaultValue: unknown;
  isSet(style: unknown): boolean;
}

interface Animatable {
  property: StyleProperty;
  kind: Kind;
  /** The value it has when nothing sets it and the element's own style doesn't say. */
  initial: unknown;
  /** The `transition-property` names that include it. */
  names: string[];
}

const animatable: Animatable[] = [];

function animates(kind: Kind, initial: unknown, properties: unknown[], ...names: string[]) {
  for (const property of properties as StyleProperty[]) animatable.push({ property, kind, initial, names: ['all', property.cssLocalName.replace('-mason-', ''), ...names] });
}

animates('number', 1, [opacityProperty]);
animates('number', 0, [flexGrowProperty], 'flex');
animates('number', 1, [flexShrinkProperty], 'flex');
animates('color', undefined, [colorProperty, caretColorProperty]);
animates('color', undefined, [textDecorationColorProperty], 'text-decoration');
animates('color', undefined, [outlineColorProperty], 'outline');
animates('color', 'transparent', [backgroundColorProperty], 'background');
animates('color', undefined, [borderTopColorProperty], 'border', 'border-color', 'border-top');
animates('color', undefined, [borderRightColorProperty], 'border', 'border-color', 'border-right');
animates('color', undefined, [borderBottomColorProperty], 'border', 'border-color', 'border-bottom');
animates('color', undefined, [borderLeftColorProperty], 'border', 'border-color', 'border-left');
animates('length', 0, [borderTopWidthProperty], 'border', 'border-width', 'border-top');
animates('length', 0, [borderRightWidthProperty], 'border', 'border-width', 'border-right');
animates('length', 0, [borderBottomWidthProperty], 'border', 'border-width', 'border-bottom');
animates('length', 0, [borderLeftWidthProperty], 'border', 'border-width', 'border-left');
animates('length', 0, [borderTopLeftRadiusProperty, borderTopRightRadiusProperty, borderBottomRightRadiusProperty, borderBottomLeftRadiusProperty], 'border-radius');
animates('length', 0, [paddingTopProperty, paddingRightProperty, paddingBottomProperty, paddingLeftProperty], 'padding');
animates('length', 0, [marginTopProperty, marginRightProperty, marginBottomProperty, marginLeftProperty], 'margin');
animates('length', undefined, [topProperty, rightProperty, bottomProperty, leftProperty], 'inset');
animates('length', undefined, [widthProperty, heightProperty, minWidthProperty, minHeightProperty, maxWidthProperty, maxHeightProperty]);
animates('length', undefined, [flexBasisProperty], 'flex');
animates('length', 0, [rowGapProperty, columnGapProperty], 'gap');
animates('length', undefined, [fontSizeProperty], 'font');
animates('text', undefined, [lineHeightProperty], 'font');
animates('text', '0px', [letterSpacingProperty]);
animates('text', '0', [wordSpacingProperty, textIndentProperty]);
animates('text', undefined, [textDecorationThicknessProperty], 'text-decoration');
animates('text', '0', [outlineWidthProperty, outlineOffsetProperty], 'outline');
animates('text', undefined, [clipPathProperty]);
animates('position', '0% 0%', [backgroundPositionProperty], 'background');
animates('position', '0% 0%', [maskPositionProperty], 'mask');
animates('position', '50% 50%', [objectPositionProperty, transformOriginProperty, perspectiveOriginProperty]);
animates('text', 'none', [perspectiveProperty]);
animates('size', 'auto', [backgroundSizeProperty], 'background');
animates('size', 'auto', [maskSizeProperty], 'mask');
animates('shadow', 'none', [boxShadowProperty]);
animates('text-shadow', 'none', [textShadowProperty]);
animates('transform', 'none', [transformProperty]);
animates('filter', 'none', [filterProperty, backdropFilterProperty]);
animates('visibility', 'visible', [visibilityProperty]);

// Core keeps only their number; the declaration with its unit is kept beside it.
const keepsDeclaration = new Set<unknown>([lineHeightProperty, letterSpacingProperty]);

const inherited = new Set<StyleProperty>(animatable.map(({ property }) => property).filter((property) => property instanceof InheritedCssProperty));

// ---------------------------------------------------------------------------------------------
// Running

interface Running extends Timing {
  view: any;
  entry: Animatable;
  mix: Mix;
  from: unknown;
  to: unknown;
  /** No rule sets the target. */
  unset: boolean;
  started: number | undefined;
  running: boolean;
  value: unknown;
  /** How much of a full transition this one covers; less when it turned another one back. */
  part: number;
  progress: number;
}

const active = new Set<Running>();
let ticking = false;

const now: () => number = typeof performance === 'object' && typeof performance.now === 'function' ? () => performance.now() : Date.now;

function tick() {
  const time = now();
  try {
    for (const run of Array.from(active)) if (active.has(run)) advance(run, time);
  } finally {
    ticking = active.size > 0;
    if (ticking) nextFrame(tick);
  }
}

function advance(run: Running, time: number) {
  // The clock starts with the first frame, so a slow style pass doesn't eat into it.
  run.started ??= time;
  const elapsed = time - run.started - run.delay;
  if (elapsed < 0) return;
  if (!run.running) {
    run.running = true;
    dispatch(run, 'transitionstart', Math.max(0, -run.delay));
  }
  if (elapsed >= run.duration) {
    active.delete(run);
    transitionsOf(run.view.style)?.runs.delete(run.entry);
    showTarget(run.view, run.entry.property);
    dispatch(run, 'transitionend', run.duration);
    return;
  }
  run.progress = run.easing(elapsed / run.duration);
  run.value = run.mix(run.progress);
  show(run.view, run.entry.property, run.value);
}

function dispatch(run: Running, eventName: string, elapsed: number) {
  for (let view = run.view; view; view = view.parent) {
    if (view.hasListeners?.(eventName)) {
      view.notify({ eventName, object: view, target: run.view, propertyName: run.entry.names[1], elapsedTime: elapsed / 1000, pseudoElement: '' });
    }
  }
}

/** Shows a value without telling the cascade. */
function show(view: any, property: StyleProperty, value: unknown) {
  withoutDefaults(() => apply(view, property, value));
  eachInheriting(view, property, (child) => apply(child, property, value));
}

function showTarget(view: any, property: StyleProperty) {
  applyTarget(view, property);
  eachInheriting(view, property, (child) => applyTarget(child, property));
}

function apply(view: any, property: StyleProperty, value: unknown) {
  if (view[property.setNative] && !keepsDeclaration.has(property)) view[property.setNative](value);
  else if (view[isMasonView_] && view._styleHelper) view._styleHelper[property.name] = value;
}

function applyTarget(view: any, property: StyleProperty) {
  const style = view.style;
  if (view[property.setNative]) view[property.setNative](isSet(style, property) ? style[property.name] : property.defaultValueKey in style ? style[property.defaultValueKey] : property.defaultValue);
  else if (isSet(style, property)) apply(view, property, style[property.name]);
  else restoreDefault(view, property.name, 0);
}

const INHERITED = 1;

function eachInheriting(view: any, property: StyleProperty, visit: (child: any) => void) {
  if (!inherited.has(property)) return;
  view.eachChild?.((child: any) => {
    if (child.style?.[property.sourceKey] === INHERITED) {
      visit(child);
      eachInheriting(child, property, visit);
    }
    return true;
  });
}

/** A rule that stops matching can leave a source with no value. */
function isSet(style: any, property: StyleProperty): boolean {
  return property.isSet(style) && style[property.name] != null;
}

/** What the cascade gives the property, or the element's own style where no rule does. */
function targetValue(view: any, { property, kind, initial }: Animatable): unknown {
  const style = view.style;
  if (isSet(style, property)) {
    if (!keepsDeclaration.has(property)) return style[property.name];
    const value = masonRawDeclaration(style, property.name, style[property.name]);
    return property.name === 'lineHeight' ? String(value) : value;
  }
  const own = view._styleHelper?.[property.name];
  if (own === undefined || own === null || own === '') return initial;
  return kind === 'color' && typeof own === 'number' ? own >>> 0 : own;
}

const transitions_ = Symbol('mason:transitions');

// The part of core's suspend count that isn't about loading.
const SUSPENDED_BY_COUNT = 0xfffff;

class Transitions {
  readonly runs = new Map<Animatable, Running>();
  private pending = new Map<Animatable, unknown>();
  private key = '';
  private readonly timings = new Map<string, Timing>();

  /** False until the view has been on screen for a frame: what it starts with doesn't play. */
  private ready = false;

  constructor(private readonly style: any) {
    this.ready = !!this.view?.isLoaded && !(this.view._suspendNativeUpdatesCount & ~SUSPENDED_BY_COUNT);
  }

  private get view(): any {
    return this.style.viewRef?.get();
  }

  private sync() {
    const { transitionProperty: properties, transitionDuration: durations, transitionTimingFunction: easings, transitionDelay: delays } = this.style;
    const key = `${properties};${durations};${easings};${delays}`;
    if (key === this.key) return;
    this.key = key;
    this.timings.clear();
    const [names, duration, easing, delay] = [properties ?? 'all', durations ?? '0s', easings ?? 'ease', delays ?? '0s'].map((list) => listOf(String(list)));
    names.forEach((name, i) => {
      const at = (list: string[]) => list[i % list.length] ?? '';
      const timing = { duration: Math.max(0, parseTime(at(duration)) ?? 0), delay: parseTime(at(delay)) ?? 0, easing: parseEasing(at(easing)) ?? DEFAULT_TRANSITION_EASING };
      name = name.toLowerCase();
      // A later entry for the same property wins.
      this.timings.delete(name);
      this.timings.set(name.startsWith('-webkit-') ? name.slice(8) : name, timing);
    });
  }

  timingOf(entry: Animatable): Timing | undefined {
    this.sync();
    let timing: Timing | undefined;
    this.timings.forEach((candidate, name) => {
      if (entry.names.includes(name)) timing = candidate;
    });
    return timing && timing.duration + timing.delay > 0 ? timing : undefined;
  }

  before(entry: Animatable) {
    const view = this.view;
    if (!this.ready || this.pending.has(entry)) return;
    const run = this.runs.get(entry);
    if (run || this.timingOf(entry)) this.pending.set(entry, run ? run.value : targetValue(view, entry));
  }

  after() {
    if (this.pending.size && !this.view?._suspendNativeUpdatesCount) this.flush();
  }

  flush() {
    if (!this.pending.size) return;
    const pending = this.pending;
    this.pending = new Map();
    const view = this.view;
    pending.forEach((from, entry) => this.change(view, entry, from));
  }

  private change(view: any, entry: Animatable, from: unknown) {
    const old = this.runs.get(entry);
    const unset = !isSet(view.style, entry.property);
    // The element's own value can't be read back while something else is shown.
    const to = old?.unset && unset ? old.to : targetValue(view, entry);
    if (old) {
      if (same(entry.kind, old.to, to)) {
        show(view, entry.property, old.value);
        return;
      }
      this.stop(old);
    }
    const timing = this.timingOf(entry);
    const mix = timing && this.ready && !same(entry.kind, from, to) ? mixValues(entry.kind, from, to) : null;
    if (!mix) return;
    let { duration, delay } = timing;
    let part = 1;
    if (old && same(entry.kind, old.from, to)) {
      // Turned back halfway: as long as it had been going.
      part = Math.min(1, Math.abs(old.progress * old.part + 1 - old.part));
      duration *= part;
      if (delay < 0) delay *= part;
    }
    const run: Running = { view, entry, mix, from: old && part < 1 ? old.to : from, to, unset, duration, delay, easing: timing.easing, started: undefined, running: false, value: mix(0), part, progress: 0 };
    this.runs.set(entry, run);
    active.add(run);
    show(view, entry.property, run.value);
    dispatch(run, 'transitionrun', Math.max(0, -delay));
    if (!ticking) {
      ticking = true;
      nextFrame(tick);
    }
  }

  private stop(run: Running) {
    active.delete(run);
    this.runs.delete(run.entry);
    dispatch(run, 'transitioncancel', run.started === undefined ? 0 : Math.max(0, now() - run.started - run.delay));
  }

  loaded() {
    nextFrame(() => (this.ready = !!this.view?.isLoaded));
  }

  /** The view left the page: every property takes its new value. */
  unloaded() {
    this.ready = false;
    this.pending.clear();
    this.runs.forEach((run) => {
      this.stop(run);
      showTarget(run.view, run.entry.property);
    });
  }
}

function transitionsOf(style: any): Transitions | undefined {
  return style?.[transitions_];
}

/** Starts the transitions a batch of style changes asked for, once core has applied it. */
export function flushTransitions(style: unknown) {
  transitionsOf(style)?.flush();
}

export function transitionsLoaded(style: unknown) {
  transitionsOf(style)?.loaded();
}

export function transitionsUnloaded(style: unknown) {
  transitionsOf(style)?.unloaded();
}

/** Whether the view's own style or a rule that can match it has a transition. */
export function declaresTransition(view: any): boolean {
  if (transitionsOf(view.style)) return true;
  const selectors: any[] = view._cssState?._match?.selectors ?? [];
  return selectors.some(({ ruleset }) => ruleset?.declarations?.some(({ property }) => property.startsWith('transition')));
}

const watched = new WeakMap<object, object>();

function findDescriptor(proto: object | null, key: string): PropertyDescriptor | undefined {
  for (; proto; proto = Object.getPrototypeOf(proto)) {
    const descriptor = Object.getOwnPropertyDescriptor(proto, key);
    if (descriptor) return descriptor;
  }
  return undefined;
}

// Set on a style, these are one native property of their own. Their longhands are what transitions.
const LOCAL_SHORTHANDS = ['padding', 'margin', 'borderRadius', 'borderColor'];

function defineSplitShorthand(result: object, proto: object, name: string) {
  const { get, set } = findDescriptor(proto, name) ?? {};
  if (!set) return;
  Object.defineProperty(result, name, {
    configurable: true,
    enumerable: false,
    get,
    set(this: any, value: unknown) {
      const longhands = splitLocalShorthand(name, value);
      if (!longhands) return set.call(this, value);
      const transitions: Transitions = this[transitions_];
      this.viewRef.get()?._batchUpdate(() => {
        for (const entry of animatable) if (longhands.some(([property]) => (property as unknown) === entry.property)) transitions.before(entry);
        set.call(this, unsetValue);
        for (const [property, part] of longhands) this[property.name] = part;
      });
    },
  });
}

function watchedProto(proto: object): object {
  let result = watched.get(proto);
  if (result) return result;
  result = Object.create(proto) as object;
  for (const entry of animatable) {
    const { name, cssName, cssLocalName } = entry.property;
    for (const key of new Set([name, cssName, cssLocalName])) {
      const { get, set } = findDescriptor(proto, key) ?? {};
      if (!set) continue;
      Object.defineProperty(result, key, {
        configurable: true,
        enumerable: false,
        get,
        set(this: any, value: unknown) {
          const transitions: Transitions = this[transitions_];
          transitions.before(entry);
          set.call(this, value);
          transitions.after();
        },
      });
    }
  }
  for (const name of LOCAL_SHORTHANDS) defineSplitShorthand(result, proto, name);
  watched.set(proto, result);
  return result;
}

function watch(style: any) {
  if (style[transitions_] || !style.viewRef?.get()?.[isMasonView_]) return;
  style[transitions_] = new Transitions(style);
  Object.setPrototypeOf(style, watchedProto(Object.getPrototypeOf(style)));
}

const longhand = (name: string, cssName: string) => new CssProperty<Style, string>({ name, cssName, valueChanged: (style) => watch(style) });

export const transitionPropertyProperty = longhand('transitionProperty', 'transition-property');
export const transitionDurationProperty = longhand('transitionDuration', 'transition-duration');
export const transitionTimingFunctionProperty = longhand('transitionTimingFunction', 'transition-timing-function');
export const transitionDelayProperty = longhand('transitionDelay', 'transition-delay');

const LONGHANDS = [transitionPropertyProperty, transitionDurationProperty, transitionTimingFunctionProperty, transitionDelayProperty];

export const transitionProperty = new ShorthandProperty<Style, string>({
  name: 'transition',
  cssName: 'transition',
  getter(this: any) {
    const [names, ...rest] = LONGHANDS.map((property) => listOf(String(this[property.name] ?? '')));
    return names.map((name, i) => [name, ...rest.map((list) => list[i % list.length] ?? '')].join(' ').trim()).join(', ');
  },
  converter(value) {
    const parts = typeof value === 'string' ? splitTransition(value) : undefined;
    return LONGHANDS.map((property, i) => [property, parts?.[i]]) as never;
  },
});

for (const property of [...LONGHANDS, transitionProperty]) property.register(Style);
