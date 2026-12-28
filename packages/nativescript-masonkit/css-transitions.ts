import { CssProperty, InheritedCssProperty, letterSpacingProperty, lineHeightProperty, ShorthandProperty, Style, textShadowProperty, unsetValue } from '@nativescript/core';
import { backgroundColorProperty, borderBottomColorProperty, borderBottomLeftRadiusProperty, borderBottomRightRadiusProperty, borderBottomWidthProperty, borderLeftColorProperty, borderLeftWidthProperty, borderRightColorProperty, borderRightWidthProperty, borderTopColorProperty, borderTopLeftRadiusProperty, borderTopRightRadiusProperty, borderTopWidthProperty, colorProperty, fontSizeProperty, heightProperty, marginBottomProperty, marginLeftProperty, marginRightProperty, marginTopProperty, minHeightProperty, minWidthProperty, opacityProperty, paddingBottomProperty, paddingLeftProperty, paddingRightProperty, paddingTopProperty, visibilityProperty, widthProperty } from '@nativescript/core/ui/styling/style-properties';
import { flexGrowProperty, flexShrinkProperty } from '@nativescript/core/ui/layouts/flexbox-layout';
import { cubicBezier, interpolateSizeList, nextFrame } from './css-keyframes';
import { type Mix, mixColors, mixFunctions, mixPositions, mixShadows, mixText } from './css-interpolate';
import { tokenizeCss } from './css-shorthands';
import { backdropFilterProperty, backgroundPositionProperty, backgroundSizeProperty, bottomProperty, caretColorProperty, clipPathProperty, columnGapProperty, filterProperty, flexBasisProperty, boxShadowProperty, leftProperty, maskPositionProperty, maskSizeProperty, masonRawDeclaration, maxHeightProperty, maxWidthProperty, objectPositionProperty, outlineColorProperty, outlineOffsetProperty, outlineWidthProperty, perspectiveOriginProperty, perspectiveProperty, rightProperty, rowGapProperty, splitLocalShorthand, textDecorationColorProperty, textDecorationThicknessProperty, textIndentProperty, topProperty, transformOriginProperty, transformProperty, wordSpacingProperty } from './properties';
import { restoreDefault, withoutDefaults } from './element-defaults';
import { isMasonView_ } from './symbols';

/**
 * CSS transitions. A view whose style has a transition gets accessors that see its animatable
 * properties change. The cascade keeps the new value; the values in between go straight to the
 * native setters, every frame, from one clock shared by all views.
 */

type Kind = 'number' | 'color' | 'length' | 'text' | 'position' | 'size' | 'shadow' | 'text-shadow' | 'transform' | 'filter' | 'visibility';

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

function asText(value: any): string | undefined {
  if (value === undefined || value === null) return undefined;
  if (typeof value === 'string') return value.trim();
  if (typeof value === 'number') return `${value}px`;
  if (typeof value.css === 'string') return value.css;
  if (typeof value.value === 'number') return value.unit === '%' ? `${value.value * 100}%` : `${value.value}px`;
  if (Array.isArray(value)) return value.map((shadow) => shadowText(shadow)).join(', ');
  return 'offsetX' in value ? shadowText(value) : undefined;
}

function shadowText(shadow: any): string {
  const lengths = [shadow.offsetX, shadow.offsetY, shadow.blurRadius].map((length) => asText(length ?? 0));
  const { r, g, b, a } = shadow.color ?? { r: 0, g: 0, b: 0, a: 255 };
  return `${lengths.join(' ')} rgba(${r}, ${g}, ${b}, ${a / 255})`;
}

const SINGLE_LENGTH = /^(-?[\d.]+)(px|%)$/;

/** The typed form core's setters take for a plain length. */
function asLength(text: string): unknown {
  const match = SINGLE_LENGTH.exec(text);
  if (!match) return text;
  return match[2] === 'px' ? parseFloat(match[1]) : { unit: '%', value: parseFloat(match[1]) / 100 };
}

/** The values between [from] and [to], or null when the change is immediate. */
export function mixValues(kind: Kind, from: any, to: any): Mix | null {
  if (kind === 'number' || (typeof from === 'number' && typeof to === 'number' && kind === 'length')) {
    const [a, b] = [Number(from), Number(to)];
    return Number.isFinite(a) && Number.isFinite(b) && a !== b ? (t) => a + (b - a) * t : null;
  }
  if (kind === 'color') return mixColors(from, to);
  const a = asText(from);
  const b = asText(to);
  if (a === undefined || b === undefined || a === b) return null;
  switch (kind) {
    case 'length': {
      const mix = mixText(a, b);
      return mix && ((t) => asLength(mix(t)));
    }
    case 'position':
      return mixPositions(a, b);
    case 'size':
      return (t) => interpolateSizeList(a, b, t);
    case 'shadow':
      return mixShadows(a, b, 4);
    case 'text-shadow':
      return mixShadows(a, b, 3);
    case 'transform':
    case 'filter':
      return mixFunctions(a, b, kind === 'transform');
    case 'visibility':
      // Visible for as long as either end is.
      return a === 'visible' || b === 'visible' ? (t) => (t <= 0 ? a : t >= 1 ? b : 'visible') : null;
    default:
      return mixText(a, b);
  }
}

// ---------------------------------------------------------------------------------------------
// Timing

type Easing = (t: number) => number;

const CURVES: Record<string, Easing> = {
  linear: (t) => t,
  ease: cubicBezier(0.25, 0.1, 0.25, 1),
  'ease-in': cubicBezier(0.42, 0, 1, 1),
  'ease-out': cubicBezier(0, 0, 0.58, 1),
  'ease-in-out': cubicBezier(0.42, 0, 0.58, 1),
  'step-start': steps(1, 'start'),
  'step-end': steps(1, 'end'),
};

function steps(count: number, position: string): Easing {
  const start = position === 'start' || position === 'jump-start';
  const jumps = position === 'jump-none' ? count - 1 : position === 'jump-both' ? count + 1 : count;
  const first = start || position === 'jump-both' ? 1 : 0;
  return (t) => Math.min(jumps, Math.max(0, (t >= 1 ? count : Math.floor(t * count)) + (t < 1 ? first : jumps - count))) / jumps;
}

const CSS_NUMBER = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i;
const STEP_POSITIONS = new Set(['jump-start', 'jump-end', 'jump-none', 'jump-both', 'start', 'end']);

/** `linear(0, 0.4 25%, 1)`: points without a place spread evenly between those with one. */
function linearPoints(args: string): Easing | undefined {
  const points: [number | undefined, number][] = [];
  for (const point of args.split(',')) {
    const trimmed = point.trim();
    if (!trimmed) return undefined;
    const tokens = trimmed.split(/\s+/);
    const values = tokens.filter((token) => !token.endsWith('%'));
    if (values.length !== 1 || !CSS_NUMBER.test(values[0])) return undefined;
    const value = Number(values[0]);
    if (!Number.isFinite(value)) return undefined;
    const pctTokens = tokens.filter((token) => token.endsWith('%'));
    if (pctTokens.length > 2) return undefined;
    const places: number[] = [];
    for (const token of pctTokens) {
      const raw = token.slice(0, -1);
      if (!CSS_NUMBER.test(raw)) return undefined;
      const place = Number(raw) / 100;
      if (!Number.isFinite(place)) return undefined;
      places.push(place);
    }
    if (!places.length) points.push([undefined, value]);
    for (const place of places) points.push([place, value]);
  }
  if (points.length < 2) return undefined;
  points[0][0] ??= 0;
  points[points.length - 1][0] ??= 1;
  for (let i = 1, last = 0; i < points.length; i++) {
    if (points[i][0] === undefined) continue;
    points[i][0] = Math.max(points[i][0], points[last][0]);
    for (let j = last + 1; j < i; j++) points[j][0] = points[last][0] + ((points[i][0] - points[last][0]) * (j - last)) / (i - last);
    last = i;
  }
  return (t) => {
    let i = 1;
    while (i < points.length - 1 && points[i][0] < t) i++;
    const [[x0, y0], [x1, y1]] = [points[i - 1], points[i]];
    return x1 > x0 ? y0 + ((y1 - y0) * (t - x0)) / (x1 - x0) : y1;
  };
}

export function parseEasing(text: string): Easing | undefined {
  const value = text.trim().toLowerCase();
  if (value in CURVES) return CURVES[value];
  const match = /^(cubic-bezier|steps|linear)\((.*)\)$/.exec(value);
  if (!match) return undefined;
  if (match[1] === 'linear') return linearPoints(match[2]);
  const args = match[2].split(',').map((arg) => arg.trim());
  if (match[1] === 'steps') {
    if (args.length < 1 || args.length > 2 || !/^[+]?\d+$/.test(args[0])) return undefined;
    const count = Number(args[0]);
    const position = args.length === 2 ? args[1] : 'end';
    if (!Number.isFinite(count) || !STEP_POSITIONS.has(position)) return undefined;
    return count > (position === 'jump-none' ? 1 : 0) ? steps(count, position) : undefined;
  }
  if (args.length !== 4 || !args.every((arg) => CSS_NUMBER.test(arg))) return undefined;
  const [x1, y1, x2, y2] = args.map(Number);
  return [x1, y1, x2, y2].every(Number.isFinite) && x1 >= 0 && x1 <= 1 && x2 >= 0 && x2 <= 1 ? cubicBezier(x1, y1, x2, y2) : undefined;
}

const TIME = /^([+-]?(?:\d+\.?\d*|\.\d+))(ms|s)$/i;

function parseTime(text: string): number | undefined {
  const match = TIME.exec(text.trim());
  return match ? parseFloat(match[1]) * (match[2].toLowerCase() === 's' ? 1000 : 1) : undefined;
}

function listOf(value: string): string[] {
  const items: string[] = [];
  for (const token of tokenizeCss(value)) if (token !== ',') items.push(token);
  return items;
}

/** The `transition` shorthand as its four longhands, or undefined when it isn't valid. */
export function splitTransition(value: string): [property: string, duration: string, easing: string, delay: string] | undefined {
  const lists: [string[], string[], string[], string[]] = [[], [], [], []];
  let entry = [undefined, undefined, undefined, undefined] as (string | undefined)[];
  const close = () => {
    ['all', '0s', 'ease', '0s'].forEach((initial, i) => lists[i].push(entry[i] ?? initial));
    entry = [undefined, undefined, undefined, undefined];
  };
  for (const token of tokenizeCss(value)) {
    if (token === ',') {
      close();
      continue;
    }
    let slot: number;
    if (parseTime(token) !== undefined) slot = entry[1] === undefined ? 1 : 3;
    else if (parseEasing(token)) slot = 2;
    else if (token.toLowerCase() === 'allow-discrete' || token.toLowerCase() === 'normal') continue;
    else slot = 0;
    if (entry[slot] !== undefined) return undefined;
    entry[slot] = token;
  }
  close();
  return lists.map((list) => list.join(', ')) as [string, string, string, string];
}

interface Timing {
  duration: number;
  delay: number;
  easing: Easing;
}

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

function same(kind: Kind, a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (kind === 'color') {
    const mix = mixColors(a, b);
    return !!mix && String(mix(0)) === String(mix(1));
  }
  const text = asText(a);
  return text !== undefined && text === asText(b);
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
      const timing = { duration: Math.max(0, parseTime(at(duration)) ?? 0), delay: parseTime(at(delay)) ?? 0, easing: parseEasing(at(easing)) ?? CURVES.ease };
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
