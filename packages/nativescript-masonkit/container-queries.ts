import { Application } from '@nativescript/core';
import { fromAstNode } from '@nativescript/core/ui/styling/css-selector';
import { CssState, StyleScope } from '@nativescript/core/ui/styling/style-scope';
import { CONTAINER, CQ, flattenContainerRules } from './container-rules';
import { offsetBox } from './geometry';
import { onContainersChanged } from './properties';
import { resolveContainerLength, isVerticalMode } from './style';
import { cssUnits } from './units';
import { isMasonView_ } from './symbols';

interface Size {
  width: number;
  height: number;
  inline: number;
  block: number;
}

type Feature = 'width' | 'height' | 'inline-size' | 'block-size' | 'aspect-ratio' | 'orientation';

/** Undefined when it can't be answered, which no `not` turns into a match. */
type Test = (size: Size, container: any) => boolean | undefined;

interface Query {
  name: string | null;
  features: Set<Feature>;
  test: Test;
}

const FEATURE = /^(width|height|inline-size|block-size|aspect-ratio|orientation)$/;
const COMPARISON = /(<=|>=|<|>|=)/;
const COMPARE: Record<string, (a: number, b: number) => boolean> = {
  '<': (a, b) => a < b,
  '>': (a, b) => a > b,
  '<=': (a, b) => a <= b,
  '>=': (a, b) => a >= b,
  '=': (a, b) => a === b,
};
const FLIPPED: Record<string, string> = { '<': '>', '>': '<', '<=': '>=', '>=': '<=', '=': '=' };

function measure(feature: Feature, size: Size): number {
  if (feature === 'width') return size.width;
  if (feature === 'height') return size.height;
  if (feature === 'inline-size') return size.inline;
  if (feature === 'block-size') return size.block;
  return size.width / size.height;
}

function valueOf(feature: Feature, text: string, container: any): number | undefined {
  if (feature !== 'aspect-ratio') return resolveContainerLength(text, container._styleHelper?.emBasis?.());
  const ratio = /^([\d.]+)\s*(?:\/\s*([\d.]+))?$/.exec(text);
  if (!ratio) return undefined;
  const num = Number(ratio[1]);
  const den = ratio[2] === undefined ? 1 : Number(ratio[2]);
  const value = num / den;
  return Number.isFinite(num) && num > 0 && Number.isFinite(den) && den > 0 && Number.isFinite(value) && value > 0 ? value : undefined;
}

function comparison(feature: Feature, op: string, text: string): Test {
  return (size, container) => {
    const value = valueOf(feature, text, container);
    return value === undefined ? undefined : COMPARE[op](measure(feature, size), value);
  };
}

const and =
  (tests: Test[]): Test =>
  (size, container) => {
    let result: boolean | undefined = true;
    for (const test of tests) {
      const next = test(size, container);
      if (next === false) return false;
      if (next === undefined) result = undefined;
    }
    return result;
  };

const or =
  (tests: Test[]): Test =>
  (size, container) => {
    let result: boolean | undefined = false;
    for (const test of tests) {
      const next = test(size, container);
      if (next) return true;
      if (next === undefined) result = undefined;
    }
    return result;
  };

function featureTest(text: string, features: Set<Feature>): Test | null {
  const use = (name: string, allowDiscrete = false): Feature | null => {
    const feature = name.trim().toLowerCase();
    if (!FEATURE.test(feature) || (!allowDiscrete && feature === 'orientation')) return null;
    features.add(feature as Feature);
    return feature as Feature;
  };
  const colon = text.indexOf(':');
  if (colon > 0) {
    const value = text.slice(colon + 1).trim();
    const [, limit, name] = /^\s*(min-|max-)?(.*)$/i.exec(text.slice(0, colon));
    if (name.trim().toLowerCase() === 'orientation') {
      const target = value.toLowerCase();
      if (limit || (target !== 'landscape' && target !== 'portrait')) return null;
      features.add('orientation');
      return (size) => (size.width > size.height ? 'landscape' : 'portrait') === target;
    }
    const feature = use(name);
    if (!feature) return null;
    return comparison(feature, limit?.toLowerCase() === 'min-' ? '>=' : limit ? '<=' : '=', value);
  }
  const parts = text.split(COMPARISON).map((part) => part.trim());
  if (parts.length === 1) {
    const feature = use(parts[0], true);
    if (!feature) return null;
    return feature === 'orientation' ? () => true : (size) => measure(feature, size) !== 0;
  }
  if (parts.length === 3) {
    const [left, op, right] = parts;
    const feature = use(left);
    if (feature) return comparison(feature, op, right);
    const second = use(right);
    return second && comparison(second, FLIPPED[op], left);
  }
  if (parts.length === 5) {
    const [left, op1, name, op2, right] = parts;
    if ((op1[0] !== '<' && op1[0] !== '>') || op1[0] !== op2[0]) return null;
    const feature = use(name);
    return feature && and([comparison(feature, FLIPPED[op1], left), comparison(feature, op2, right)]);
  }
  return null;
}

function closing(text: string, open: number): number {
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === '(') depth++;
    else if (text[i] === ')' && --depth === 0) return i;
  }
  return -1;
}

const unknown: Test = () => undefined;
const NESTED = /^\s*(\(|not\b|(?!calc|min|max|clamp)[\w-]+\()/i;

function conditionTest(text: string, features: Set<Feature>): Test | null {
  let rest = text.trim();
  const negated = /^not(?=[\s(])/i.test(rest);
  if (negated) rest = rest.slice(3).trim();
  const tests: Test[] = [];
  let joiner: string | null = null;
  while (rest) {
    const open = rest.indexOf('(');
    const close = open < 0 ? -1 : closing(rest, open);
    if (close < 0) return null;
    const inside = rest.slice(open + 1, close);
    // style() and scroll-state()
    const test = open > 0 ? unknown : NESTED.test(inside) ? conditionTest(inside, features) : (featureTest(inside, features) ?? unknown);
    if (!test) return null;
    tests.push(test);
    rest = rest.slice(close + 1).trim();
    if (!rest) break;
    const next = /^(and|or)(?=[\s(])/i.exec(rest)?.[1].toLowerCase();
    if (!next || negated || (joiner && joiner !== next)) return null;
    joiner = next;
    rest = rest.slice(next.length).trim();
    if (!rest) return null;
  }
  if (!tests.length) return null;
  if (negated) {
    return (size, container) => {
      const result = tests[0](size, container);
      return result === undefined ? undefined : !result;
    };
  }
  return joiner === 'or' ? or(tests) : and(tests);
}

const RESERVED_NAME = /^(?:none|and|or)$/i;

/** Null for one that never matches. */
export function parseContainerQuery(text: string): Query | null {
  const [, name] = /^\s*(?!not(?:[\s(]|$))([\w-]+)(?![\w-]*\()/i.exec(text) ?? [];
  if (name && RESERVED_NAME.test(name)) return null;
  const features = new Set<Feature>();
  const condition = name ? text.slice(text.indexOf(name) + name.length).trim() : text;
  if (name && !condition) return { name, features, test: () => true };
  const test = conditionTest(condition, features);
  return test && { name: name ?? null, features, test };
}

interface Declaration {
  property: string;
  value: unknown;
}

/** What a ruleset asks of containers. */
interface RuleInfo {
  queries: (Query | null)[];
  /** The declarations with `cq*` units, by index. */
  units: Map<number, { property: string; value: string }> | null;
  resolved: Map<string, unknown>;
}

const info_ = Symbol('[[containerInfo]]');
const container_ = Symbol('[[container]]');
const uses_ = Symbol('[[containerUses]]');

function infoOf(ruleset: any): RuleInfo | null {
  let info: RuleInfo | null | undefined = ruleset[info_];
  if (info !== undefined) return info;
  info = null;
  const declarations: Declaration[] = ruleset.declarations;
  if (declarations?.some(({ property }) => property === CONTAINER || property.startsWith(CQ))) {
    const queries = declarations.filter(({ property }) => property === CONTAINER).map(({ value }) => parseContainerQuery(String(value)));
    ruleset.declarations = declarations.filter(({ property }) => property !== CONTAINER);
    const units = new Map<number, { property: string; value: string }>();
    ruleset.declarations.forEach(({ property, value }: Declaration, i: number) => {
      if (property.startsWith(CQ)) units.set(i, { property: property.slice(CQ.length), value: String(value) });
    });
    info = { queries, units: units.size ? units : null, resolved: new Map() };
  }
  ruleset[info_] = info;
  return info;
}

/** An element queried by others. */
class Container {
  size: Size | null = null;
  private vertical?: boolean;
  readonly users = new Set<any>();
  private readonly changed = () => measureSoon(this);

  constructor(readonly view: any) {
    view.on('layoutChanged', this.changed);
    measureSoon(this);
  }

  /** Whether the size is another than before. */
  update(): boolean {
    const { width, height, border, padding } = offsetBox(this.view);
    // Not laid out yet.
    if (!width && !height && !this.size) return false;
    const w = Math.max(0, width - border[1] - border[3] - padding[1] - padding[3]);
    const h = Math.max(0, height - border[0] - border[2] - padding[0] - padding[2]);
    const vertical = isVerticalMode(this.view._styleHelper?.writingMode);
    if (this.size?.width === w && this.size.height === h && this.vertical === vertical) return false;
    this.vertical = vertical;
    this.size = { width: w, height: h, inline: vertical ? h : w, block: vertical ? w : h };
    return true;
  }

  release(user: any) {
    this.users.delete(user);
    if (this.users.size) return;
    this.view.off('layoutChanged', this.changed);
    this.view[container_] = undefined;
  }
}

/** What an element's styles came from, to tell whether they still hold. */
interface Uses {
  containers: Set<Container>;
  answers: string;
}

const stale = new Set<Container>();
// Loaded elements with a rule that asks for a container.
const asking = new Set<any>();
let allStale = false;
let scheduled = false;

function schedule() {
  if (scheduled) return;
  scheduled = true;
  queueMicrotask(flush);
}

function measureSoon(container: Container) {
  stale.add(container);
  schedule();
}

function flush() {
  scheduled = false;
  if (allStale) {
    allStale = false;
    for (const view of [...asking]) refresh(view);
  }
  for (const container of [...stale]) {
    stale.delete(container);
    if (!container.users.size || !container.update()) continue;
    for (const view of [...container.users]) refresh(view);
  }
}

onContainersChanged(() => {
  if (!asking.size) return;
  allStale = true;
  schedule();
});

const NEEDS_BLOCK = new Set<Feature>(['block-size', 'aspect-ratio', 'orientation']);

function answersTo(view: any, name: string | null, features: Set<Feature>): boolean {
  const { containerType = 'normal', containerName = 'none' } = view.style ?? {};
  const rawName = String(containerName).trim();
  if (name && (rawName.toLowerCase() === 'none' || !rawName.split(/\s+/).includes(name))) return false;
  if (!features.size || containerType === 'size') return true;
  if (containerType !== 'inline-size') return false;
  const block: Feature = isVerticalMode(view._styleHelper?.writingMode) ? 'width' : 'height';
  for (const feature of features) if (feature === block || NEEDS_BLOCK.has(feature)) return false;
  return true;
}

function containerFor(view: any, name: string | null, features: Set<Feature>, uses: Uses): Container | null {
  for (let at = view.parent; at; at = at.parent) {
    if (!at[isMasonView_] || !answersTo(at, name, features)) continue;
    const container: Container = (at[container_] ??= new Container(at));
    uses.containers.add(container);
    return container;
  }
  return null;
}

function holds(query: Query | null, view: any, uses: Uses): boolean {
  if (!query) return false;
  const container = containerFor(view, query.name, query.features, uses);
  if (!container) return false;
  if (!query.features.size) return query.test(null, container.view) === true;
  return !!container.size && query.test(container.size, container.view) === true;
}

const WIDTH = new Set<Feature>(['width']);
const HEIGHT = new Set<Feature>(['height']);
const INLINE = new Set<Feature>(['inline-size']);
const BLOCK = new Set<Feature>(['block-size']);
const CQ_LENGTH = /("(?:[^"\\]|\\[^])*"|'(?:[^'\\]|\\[^])*')|(^|[^\w-])([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)cq(w|h|i|b|min|max)(?![\w-])/gi;

/** `value` with its `cq*` lengths in px. Without a container they are of the viewport. */
function resolveUnits(value: string, view: any, uses: Uses): string {
  const along = (features: Set<Feature>, side: keyof Size) => {
    const size = containerFor(view, null, features, uses)?.size;
    return size ? size[side] : side === 'height' || side === 'block' ? cssUnits.viewportHeight : cssUnits.viewportWidth;
  };
  const basis: Record<string, () => number> = {
    w: () => along(WIDTH, 'width'),
    h: () => along(HEIGHT, 'height'),
    i: () => along(INLINE, 'inline'),
    b: () => along(BLOCK, 'block'),
    min: () => Math.min(along(INLINE, 'inline'), along(BLOCK, 'block')),
    max: () => Math.max(along(INLINE, 'inline'), along(BLOCK, 'block')),
  };
  // A bare number is what a plain view reads as this unit.
  const suffix = view[isMasonView_] ? 'px' : '';
  return value.replace(CQ_LENGTH, (match, text, before, number, unit) => (text ? match : `${before}${Math.round(Number(number) * basis[unit.toLowerCase()]() * 100) / 10000}${suffix}`));
}

const RESOLVED_LIMIT = 32;

function resolvedSelector(selector: any, info: RuleInfo, view: any, uses: Uses): any {
  const values = new Map([...info.units].map(([i, { property, value }]) => [i, { property, value: resolveUnits(value, view, uses) }]));
  const key = [...values.values()].map(({ value }) => value).join(';') + (view[isMasonView_] ? '' : ' plain');
  uses.answers += key;
  let ruleset: any = info.resolved.get(key);
  if (!ruleset) {
    ruleset = Object.create(selector.ruleset);
    ruleset.declarations = selector.ruleset.declarations.flatMap((declaration: Declaration, i: number) => {
      const resolved = values.get(i);
      if (!resolved) return declaration;
      return fromAstNode({ type: 'rule', selectors: [], declarations: [{ type: 'declaration', ...resolved }] } as any).declarations;
    });
    if (info.resolved.size >= RESOLVED_LIMIT) info.resolved.clear();
    info.resolved.set(key, ruleset);
  }
  const resolved = Object.create(selector);
  Object.defineProperty(resolved, 'ruleset', { value: ruleset, writable: true });
  return resolved;
}

/** The selectors whose containers have the sizes they ask for. */
function answer(selectors: any[], view: any, uses: Uses): any[] {
  const active: any[] = [];
  for (const selector of selectors) {
    const info = infoOf(selector.ruleset);
    if (!info) {
      active.push(selector);
      continue;
    }
    const ok = info.queries.every((query) => holds(query, view, uses));
    uses.answers += ok ? '1' : '0';
    if (ok) active.push(info.units ? resolvedSelector(selector, info, view, uses) : selector);
  }
  return active;
}

function track(view: any, uses: Uses | null) {
  const before: Uses | undefined = view[uses_];
  view[uses_] = uses ?? undefined;
  if (uses) {
    asking.add(view);
    for (const container of uses.containers) container.users.add(view);
  } else asking.delete(view);
  if (before) for (const container of before.containers) if (!uses?.containers.has(container)) container.release(view);
}

function refresh(view: any) {
  const state = view._cssState;
  const before: Uses | undefined = view[uses_];
  if (!before || !state?._match) return;
  const uses: Uses = { containers: new Set(), answers: '' };
  answer(state._match.selectors, view, uses);
  if (uses.answers === before.answers) track(view, uses);
  else state.updateDynamicState();
}

const cssState = CssState.prototype as any;
const { updateMatch, updateDynamicState, onUnloaded } = cssState;

cssState.updateMatch = function (this: any) {
  updateMatch.call(this);
  this._asksContainers = !!this._match?.selectors?.some((selector: any) => infoOf(selector.ruleset));
};

cssState.updateDynamicState = function (this: any) {
  const view = this.viewRef.get();
  if (!view || !this._asksContainers) {
    if (view?.[uses_]) track(view, null);
    return updateDynamicState.call(this);
  }
  const match = this._match;
  const { selectors } = match;
  const uses: Uses = { containers: new Set(), answers: '' };
  match.selectors = answer(selectors, view, uses);
  track(view, uses);
  try {
    updateDynamicState.call(this);
  } finally {
    match.selectors = selectors;
  }
};

cssState.onUnloaded = function (this: any) {
  const view = this.viewRef.get();
  if (view?.[uses_]) track(view, null);
  onUnloaded.call(this);
};

// CSS that arrives as text at run time. What the bundler sees goes through container-loader.js.
const flattened = (css: unknown) => (typeof css === 'string' ? flattenContainerRules(css) : css);

const scope = StyleScope.prototype as any;
for (const name of ['setCss', 'appendCss']) {
  const add = scope[name];
  scope[name] = function (this: any, css: unknown, ...rest: unknown[]) {
    return add.call(this, flattened(css), ...rest);
  };
}

const application = Application as any;
const addCss = application?.addCss;
if (addCss) {
  application.addCss = function (this: any, css: unknown, ...rest: unknown[]) {
    return addCss.call(application, flattened(css), ...rest);
  };
}
