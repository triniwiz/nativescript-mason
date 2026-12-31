import { cubicBezier, interpolateSizeList } from './css-keyframe-engine';
import { type Mix, mixColors, mixFunctions, mixPositions, mixShadows, mixText } from './css-interpolate';
import { tokenizeCss } from './css-shorthands';

export type TransitionKind = 'number' | 'color' | 'length' | 'text' | 'position' | 'size' | 'shadow' | 'text-shadow' | 'transform' | 'filter' | 'visibility';
export type TransitionEasing = (t: number) => number;

export interface TransitionTiming {
  duration: number;
  delay: number;
  easing: TransitionEasing;
}

export function transitionValueAsText(value: any): string | undefined {
  if (value === undefined || value === null) return undefined;
  if (typeof value === 'string') return value.trim();
  if (typeof value === 'number') return `${value}px`;
  if (typeof value.css === 'string') return value.css;
  if (typeof value.value === 'number') return value.unit === '%' ? `${value.value * 100}%` : `${value.value}px`;
  if (Array.isArray(value)) return value.map((shadow) => shadowText(shadow)).join(', ');
  return 'offsetX' in value ? shadowText(value) : undefined;
}

function shadowText(shadow: any): string {
  const lengths = [shadow.offsetX, shadow.offsetY, shadow.blurRadius].map((length) => transitionValueAsText(length ?? 0));
  const { r, g, b, a } = shadow.color ?? { r: 0, g: 0, b: 0, a: 255 };
  return `${lengths.join(' ')} rgba(${r}, ${g}, ${b}, ${a / 255})`;
}

const SINGLE_LENGTH = /^(-?[\d.]+)(px|%)$/;

/** The typed form setters take for a plain length. */
function asLength(text: string): unknown {
  const match = SINGLE_LENGTH.exec(text);
  if (!match) return text;
  return match[2] === 'px' ? parseFloat(match[1]) : { unit: '%', value: parseFloat(match[1]) / 100 };
}

/** The values between [from] and [to], or null when the change is immediate. */
export function mixValues(kind: TransitionKind, from: any, to: any): Mix | null {
  if (kind === 'number' || (typeof from === 'number' && typeof to === 'number' && kind === 'length')) {
    const [a, b] = [Number(from), Number(to)];
    return Number.isFinite(a) && Number.isFinite(b) && a !== b ? (t) => a + (b - a) * t : null;
  }
  if (kind === 'color') return mixColors(from, to);
  const a = transitionValueAsText(from);
  const b = transitionValueAsText(to);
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

export function sameTransitionValue(kind: TransitionKind, a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (kind === 'color') {
    const mix = mixColors(a, b);
    return !!mix && String(mix(0)) === String(mix(1));
  }
  const text = transitionValueAsText(a);
  return text !== undefined && text === transitionValueAsText(b);
}

// ---------------------------------------------------------------------------------------------
// Timing

function steps(count: number, position: string): TransitionEasing {
  const start = position === 'start' || position === 'jump-start';
  const jumps = position === 'jump-none' ? count - 1 : position === 'jump-both' ? count + 1 : count;
  const first = start || position === 'jump-both' ? 1 : 0;
  return (t) => Math.min(jumps, Math.max(0, (t >= 1 ? count : Math.floor(t * count)) + (t < 1 ? first : jumps - count))) / jumps;
}

const CURVES: Record<string, TransitionEasing> = {
  linear: (t) => t,
  ease: cubicBezier(0.25, 0.1, 0.25, 1),
  'ease-in': cubicBezier(0.42, 0, 1, 1),
  'ease-out': cubicBezier(0, 0, 0.58, 1),
  'ease-in-out': cubicBezier(0.42, 0, 0.58, 1),
  'step-start': steps(1, 'start'),
  'step-end': steps(1, 'end'),
};

export const DEFAULT_TRANSITION_EASING: TransitionEasing = CURVES.ease;

const CSS_NUMBER = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i;
const STEP_POSITIONS = new Set(['jump-start', 'jump-end', 'jump-none', 'jump-both', 'start', 'end']);

/** `linear(0, 0.4 25%, 1)`: points without a place spread evenly between those with one. */
function linearPoints(args: string): TransitionEasing | undefined {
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
    points[i][0] = Math.max(points[i][0]!, points[last][0]!);
    for (let j = last + 1; j < i; j++) points[j][0] = points[last][0]! + ((points[i][0]! - points[last][0]!) * (j - last)) / (i - last);
    last = i;
  }
  return (t) => {
    let i = 1;
    while (i < points.length - 1 && points[i][0]! < t) i++;
    const [[x0, y0], [x1, y1]] = [points[i - 1], points[i]];
    return x1! > x0! ? y0 + ((y1 - y0) * (t - x0!)) / (x1! - x0!) : y1;
  };
}

export function parseEasing(text: string): TransitionEasing | undefined {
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

export function parseTransitionTime(text: string): number | undefined {
  const match = TIME.exec(text.trim());
  return match ? parseFloat(match[1]) * (match[2].toLowerCase() === 's' ? 1000 : 1) : undefined;
}

export function transitionListOf(value: string): string[] {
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
    if (parseTransitionTime(token) !== undefined) slot = entry[1] === undefined ? 1 : 3;
    else if (parseEasing(token)) slot = 2;
    else if (token.toLowerCase() === 'allow-discrete' || token.toLowerCase() === 'normal') continue;
    else slot = 0;
    if (entry[slot] !== undefined) return undefined;
    entry[slot] = token;
  }
  close();
  return lists.map((list) => list.join(', ')) as [string, string, string, string];
}
