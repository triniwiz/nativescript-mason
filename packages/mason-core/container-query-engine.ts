import { CONTAINER, CQ, flattenContainerRules } from './container-rules';
import { resolveContainerLength, isVerticalMode } from './style';
import { cssUnits } from './units';
import { isMasonView_ } from './symbols';

export { CONTAINER, CQ, flattenContainerRules };

export interface ContainerSize {
  width: number;
  height: number;
  inline: number;
  block: number;
}

export type ContainerFeature = 'width' | 'height' | 'inline-size' | 'block-size' | 'aspect-ratio' | 'orientation';

/** Undefined when it can't be answered, which no `not` turns into a match. */
export type ContainerTest = (size: ContainerSize, container: any) => boolean | undefined;

export interface ContainerQuery {
  name: string | null;
  features: Set<ContainerFeature>;
  test: ContainerTest;
}

const FEATURE = /^(width|height|inline-size|block-size|aspect-ratio|orientation)$/;
/** `<ratio>`: numbers from 0 up. */
const RATIO = /^((?:\d*\.)?\d+)\s*(?:\/\s*((?:\d*\.)?\d+))?$/;
const COMPARISON = /(<=|>=|<|>|=)/;
const COMPARE: Record<string, (a: number, b: number) => boolean> = {
  '<': (a, b) => a < b,
  '>': (a, b) => a > b,
  '<=': (a, b) => a <= b,
  '>=': (a, b) => a >= b,
  '=': (a, b) => a === b,
};
const FLIPPED: Record<string, string> = { '<': '>', '>': '<', '<=': '>=', '>=': '<=', '=': '=' };

function measure(feature: ContainerFeature, size: ContainerSize): number {
  if (feature === 'width') return size.width;
  if (feature === 'height') return size.height;
  if (feature === 'inline-size') return size.inline;
  if (feature === 'block-size') return size.block;
  return size.width / size.height;
}

function valueOf(feature: ContainerFeature, text: string, container: any): number | undefined {
  if (feature !== 'aspect-ratio') return resolveContainerLength(text, container?._styleHelper?.emBasis?.());
  const ratio = RATIO.exec(text);
  if (!ratio) return undefined;
  const den = Number(ratio[2] ?? 1);
  // Anything over 0, 0 / 0 too, is wider than every container.
  return den === 0 ? Infinity : Number(ratio[1]) / den;
}

function comparison(feature: ContainerFeature, op: string, text: string): ContainerTest {
  return (size, container) => {
    const value = valueOf(feature, text, container);
    return value === undefined ? undefined : COMPARE[op](measure(feature, size), value);
  };
}

const and =
  (tests: ContainerTest[]): ContainerTest =>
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
  (tests: ContainerTest[]): ContainerTest =>
  (size, container) => {
    let result: boolean | undefined = false;
    for (const test of tests) {
      const next = test(size, container);
      if (next) return true;
      if (next === undefined) result = undefined;
    }
    return result;
  };

function featureTest(text: string, features: Set<ContainerFeature>): ContainerTest | null {
  const use = (name: string, allowDiscrete = false): ContainerFeature | null => {
    const feature = name.trim().toLowerCase();
    if (!FEATURE.test(feature) || (!allowDiscrete && feature === 'orientation')) return null;
    features.add(feature as ContainerFeature);
    return feature as ContainerFeature;
  };
  const colon = text.indexOf(':');
  if (colon > 0) {
    const value = text.slice(colon + 1).trim();
    const [, limit, name] = /^\s*(min-|max-)?(.*)$/i.exec(text.slice(0, colon))!;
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

const unknown: ContainerTest = () => undefined;
const NESTED = /^\s*(\(|not\b|(?!calc|min|max|clamp)[\w-]+\()/i;

function conditionTest(text: string, features: Set<ContainerFeature>): ContainerTest | null {
  let rest = text.trim();
  const negated = /^not(?=[\s(])/i.test(rest);
  if (negated) rest = rest.slice(3).trim();
  const tests: ContainerTest[] = [];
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
export function parseContainerQuery(text: string): ContainerQuery | null {
  const [, name] = /^\s*(?!not(?:[\s(]|$))([\w-]+)(?![\w-]*\()/i.exec(text) ?? [];
  if (name && RESERVED_NAME.test(name)) return null;
  const features = new Set<ContainerFeature>();
  const condition = name ? text.slice(text.indexOf(name) + name.length).trim() : text;
  if (name && !condition) return { name, features, test: () => true };
  const test = conditionTest(condition, features);
  return test && { name: name ?? null, features, test };
}

const NEEDS_BLOCK = new Set<ContainerFeature>(['block-size', 'aspect-ratio', 'orientation']);

export function containerAnswersTo(view: any, name: string | null, features: Set<ContainerFeature>): boolean {
  const { containerType = 'normal', containerName = 'none' } = view.style ?? {};
  const rawName = String(containerName).trim();
  if (name && (rawName.toLowerCase() === 'none' || !rawName.split(/\s+/).includes(name))) return false;
  if (!features.size || containerType === 'size') return true;
  if (containerType !== 'inline-size') return false;
  const block: ContainerFeature = isVerticalMode(view._styleHelper?.writingMode) ? 'width' : 'height';
  for (const feature of features) if (feature === block || NEEDS_BLOCK.has(feature)) return false;
  return true;
}

export const CQ_WIDTH = new Set<ContainerFeature>(['width']);
export const CQ_HEIGHT = new Set<ContainerFeature>(['height']);
export const CQ_INLINE = new Set<ContainerFeature>(['inline-size']);
export const CQ_BLOCK = new Set<ContainerFeature>(['block-size']);
export const CQ_LENGTH = /("(?:[^"\\]|\\[^])*"|'(?:[^'\\]|\\[^])*')|(^|[^\w-])([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)cq(w|h|i|b|min|max)(?![\w-])/gi;

/** `value` with its `cq*` lengths in px. Without a container they are of the viewport. */
export function resolveContainerUnits(value: string, view: any, sizeFor: (features: Set<ContainerFeature>) => ContainerSize | null | undefined): string {
  const along = (features: Set<ContainerFeature>, side: keyof ContainerSize) => {
    const size = sizeFor(features);
    return size ? size[side] : side === 'height' || side === 'block' ? cssUnits.viewportHeight : cssUnits.viewportWidth;
  };
  const basis: Record<string, () => number> = {
    w: () => along(CQ_WIDTH, 'width'),
    h: () => along(CQ_HEIGHT, 'height'),
    i: () => along(CQ_INLINE, 'inline'),
    b: () => along(CQ_BLOCK, 'block'),
    min: () => Math.min(along(CQ_INLINE, 'inline'), along(CQ_BLOCK, 'block')),
    max: () => Math.max(along(CQ_INLINE, 'inline'), along(CQ_BLOCK, 'block')),
  };
  // A bare number is what a plain view reads as this unit.
  const suffix = view?.[isMasonView_] ? 'px' : '';
  return value.replace(CQ_LENGTH, (match, text, before, number, unit) => (text ? match : `${before}${Math.round(Number(number) * basis[unit.toLowerCase()]() * 100) / 10000}${suffix}`));
}
