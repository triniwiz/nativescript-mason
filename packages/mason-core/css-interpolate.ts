import { getMasonHost, type MasonColor } from './host';
import { tokenizeCss } from './css-shorthands';
import { interpolatePositionList } from './css-keyframe-engine';
import { type Matrix3d, mixMatrix3d, multiply, perspective, rotation, scaling, translation } from './css-matrix3d';

/** A value between two others, at a progress that easing can take outside 0-1. */
export type Mix = (t: number) => unknown;

const NUMERIC = /^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)([a-z]+|%)?$/i;
const FUNCTION = /^([a-z][a-z0-9-]*)\((.*)\)$/is;
const MATH = /^(calc|min|max|clamp)$/i;
const DEGREES: Record<string, number> = { deg: 1, grad: 0.9, rad: 180 / Math.PI, turn: 360 };
const FILTER_AMOUNT = /^(brightness|contrast|grayscale|invert|opacity|saturate|sepia)$/;
// The function that changes nothing, by the value of each argument.
const IDENTITY_ONE = /^(scale[xyz]?|scale3d|brightness|contrast|opacity|saturate)$/;

const round = (value: number) => Math.round(value * 10000) / 10000;
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;

type Rgba = [number, number, number, number];

export function parseColor(value: unknown): Rgba | null {
  if (value && typeof value === 'object') {
    const { r, g, b, a } = value as MasonColor;
    return typeof r === 'number' && typeof a === 'number' ? [r, g, b, a] : null;
  }
  if (typeof value === 'number') return [(value >> 16) & 255, (value >> 8) & 255, value & 255, (value >>> 24) & 255];
  if (typeof value !== 'string' || !value || NUMERIC.test(value)) return null;
  if (value.toLowerCase() === 'transparent') return [0, 0, 0, 0];
  try {
    const color = getMasonHost().parseColor(value);
    if (!color) return null;
    return [color.r, color.g, color.b, color.a];
  } catch {
    return null;
  }
}

/** Colors mix with their alpha multiplied in, so a fade from transparent has no dark edge. */
function mixRgba(a: Rgba, b: Rgba): (t: number) => Rgba {
  return (t) => {
    const alpha = Math.min(255, Math.max(0, lerp(a[3], b[3], t)));
    if (alpha === 0) return [0, 0, 0, 0];
    const channel = (i: number) => Math.min(255, Math.max(0, Math.round(lerp(a[i] * a[3], b[i] * b[3], t) / alpha)));
    return [channel(0), channel(1), channel(2), Math.round(alpha)];
  };
}

export function mixColors(from: unknown, to: unknown): Mix | null {
  const a = parseColor(from);
  const b = parseColor(to);
  if (!a || !b) return null;
  const mix = mixRgba(a, b);
  return (t) => {
    const [r, g, blue, alpha] = mix(t);
    return getMasonHost().createColor(alpha, r, g, blue);
  };
}

type TextMix = (t: number) => string;

const LENGTH_UNIT = /^(?:px|cm|mm|q|in|pt|pc|em|rem|ex|ch|cap|ic|lh|rlh|vw|vh|vi|vb|vmin|vmax|svw|svh|svi|svb|svmin|svmax|lvw|lvh|lvi|lvb|lvmin|lvmax|dvw|dvh|dvi|dvb|dvmin|dvmax|cqw|cqh|cqi|cqb|cqmin|cqmax)$/;
const isLengthOrPercent = (unit: string) => unit === '%' || LENGTH_UNIT.test(unit);

function mixNumbers(a: RegExpExecArray, b: RegExpExecArray): TextMix | null {
  const x = parseFloat(a[1]);
  const y = parseFloat(b[1]);
  let from = (a[2] ?? '').toLowerCase();
  let to = (b[2] ?? '').toLowerCase();
  if (from !== to) {
    if (from in DEGREES && to in DEGREES) return (t) => `${round(lerp(x * DEGREES[from], y * DEGREES[to], t))}deg`;
    // A unitless 0 is a length, a percentage or an angle, whichever the other side is.
    if (!from) from = x === 0 ? to : 'px';
    if (!to) to = y === 0 ? from : 'px';
  }
  if (from === to) return (t) => `${round(lerp(x, y, t))}${from}`;
  if (!isLengthOrPercent(from) || !isLengthOrPercent(to)) return null;
  if (x === 0) return (t) => `${round(y * t)}${to}`;
  if (y === 0) return (t) => `${round(x * (1 - t))}${from}`;
  return (t) => `calc(${round(x * (1 - t))}${from} + ${round(y * t)}${to})`;
}

function mixToken(a: string, b: string): TextMix | null {
  if (a === b) return () => a;
  const x = NUMERIC.exec(a);
  const y = NUMERIC.exec(b);
  if (x && y) return mixNumbers(x, y);
  const from = parseColor(a);
  const to = from && parseColor(b);
  if (to) {
    const mix = mixRgba(from, to);
    return (t) => {
      const [r, g, blue, alpha] = mix(t);
      return `rgba(${r}, ${g}, ${blue}, ${round(alpha / 255)})`;
    };
  }
  const f = FUNCTION.exec(a);
  const g = FUNCTION.exec(b);
  if (!f || !g || f[1].toLowerCase() !== g[1].toLowerCase() || MATH.test(f[1])) return null;
  const args = mixTokens(tokenizeCss(f[2]), tokenizeCss(g[2]));
  return args && ((t) => `${f[1]}(${args(t)})`);
}

function mixTokens(a: string[], b: string[]): TextMix | null {
  if (a.length !== b.length) return null;
  const parts = a.map((token, i) => mixToken(token, b[i]));
  return parts.every((part) => part) ? (t) => parts.map((part) => part(t)).join(' ') : null;
}

export function mixText(from: string, to: string): TextMix | null {
  return mixTokens(tokenizeCss(from), tokenizeCss(to));
}

function layersOf(value: string): string[][] {
  if (isNone(value)) return [];
  const layers: string[][] = [[]];
  for (const token of tokenizeCss(value)) {
    if (token === ',') layers.push([]);
    else layers[layers.length - 1].push(token);
  }
  return layers;
}

const isNone = (value: string) => !value.trim() || value.trim().toLowerCase() === 'none';

/** One shadow as `[inset] x y blur spread color`, the same parts for each. */
function shadow(tokens: string[], lengths: number): { inset: boolean; tokens: string[] } {
  const numbers = tokens.filter((token) => NUMERIC.test(token) || MATH.test(token.split('(')[0]));
  const inset = tokens.some((token) => token.toLowerCase() === 'inset');
  const color = tokens.find((token) => !numbers.includes(token) && token.toLowerCase() !== 'inset') ?? 'black';
  while (numbers.length < lengths) numbers.push('0px');
  return { inset, tokens: [...numbers, color] };
}

/** `box-shadow` (4 lengths) and `text-shadow` (3); a missing shadow grows from an empty one. */
export function mixShadows(from: string, to: string, lengths: number): TextMix | null {
  const a = layersOf(from).map((tokens) => shadow(tokens, lengths));
  const b = layersOf(to).map((tokens) => shadow(tokens, lengths));
  const empty = (inset: boolean) => ({ inset, tokens: [...Array(lengths).fill('0px'), 'transparent'] });
  const parts: TextMix[] = [];
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    const x = a[i] ?? empty(b[i].inset);
    const y = b[i] ?? empty(a[i].inset);
    const mix = x.inset === y.inset ? mixTokens(x.tokens, y.tokens) : null;
    if (!mix) return null;
    parts.push(x.inset ? (t) => `inset ${mix(t)}` : mix);
  }
  return parts.length ? (t) => parts.map((part) => part(t)).join(', ') : null;
}

interface Call {
  name: string;
  args: string[];
}

export function callsOf(value: string): Call[] | null {
  if (isNone(value)) return [];
  const calls: Call[] = [];
  for (const token of tokenizeCss(value)) {
    const match = FUNCTION.exec(token);
    if (!match) return null;
    const name = match[1].toLowerCase();
    let args = tokenizeCss(match[2]);
    if (name !== 'drop-shadow') args = args.filter((arg) => arg !== ',');
    if (FILTER_AMOUNT.test(name)) args = [args[0]?.endsWith('%') ? String(parseFloat(args[0]) / 100) : (args[0] ?? '1')];
    calls.push({ name, args });
  }
  return calls;
}

function identity({ name, args }: Call): Call {
  if (name === 'drop-shadow') return { name, args: ['0px', '0px', '0px', 'transparent'] };
  if (name === 'matrix') return { name, args: ['1', '0', '0', '1', '0', '0'] };
  if (name === 'matrix3d') return { name, args: '1000010000100001'.split('') };
  if (name === 'perspective') return { name, args: ['none'] };
  // About the other's axis.
  if (name === 'rotate3d') return { name, args: [...args.slice(0, 3), '0deg'] };
  return { name, args: args.map(() => (IDENTITY_ONE.test(name) ? '1' : '0')) };
}

const AXES = 'xy';

/** `translateX(4px)` as `translate(4px, 0px)`, so both ends of a mix have the same function. */
function inPlane({ name, args }: Call): Call {
  const family = name.startsWith('translate') ? 'translate' : name.startsWith('scale') ? 'scale' : name === 'rotatez' ? 'rotate' : undefined;
  if (!family || name.endsWith('3d') || (name.endsWith('z') && family !== 'rotate')) return { name, args };
  if (family === 'rotate') return { name: family, args };
  const rest = family === 'scale' ? '1' : '0px';
  const axis = AXES.indexOf(name.slice(family.length));
  if (name !== family) return { name: family, args: axis ? [rest, args[0]] : [args[0], rest] };
  return { name, args: [args[0], args[1] ?? (family === 'scale' ? args[0] : rest)] };
}

type Matrix = [number, number, number, number, number, number];

const pixels = (arg: string | undefined) => {
  const match = NUMERIC.exec(arg ?? '0');
  return match && (!match[2] || match[2].toLowerCase() === 'px') ? parseFloat(match[1]) : NaN;
};

const radians = (arg: string | undefined) => {
  const match = NUMERIC.exec(arg ?? '0');
  const unit = (match?.[2] ?? 'deg').toLowerCase();
  return match && unit in DEGREES ? (parseFloat(match[1]) * DEGREES[unit] * Math.PI) / 180 : NaN;
};

function matrixOf(calls: Call[]): Matrix | null {
  let m: Matrix = [1, 0, 0, 1, 0, 0];
  for (const call of calls) {
    const { name, args } = inPlane(call);
    let n: Matrix;
    if (name === 'translate') n = [1, 0, 0, 1, pixels(args[0]), pixels(args[1])];
    else if (name === 'scale') n = [parseFloat(args[0]), 0, 0, parseFloat(args[1]), 0, 0];
    else if (name === 'rotate') {
      const angle = radians(args[0]);
      n = [Math.cos(angle), Math.sin(angle), -Math.sin(angle), Math.cos(angle), 0, 0];
    } else if (name === 'skew' || name === 'skewx' || name === 'skewy') {
      const y = name === 'skewy' ? args[0] : args[1];
      n = [1, Math.tan(radians(y)), Math.tan(radians(name === 'skewy' ? '0' : args[0])), 1, 0, 0];
    } else if (name === 'matrix' && args.length === 6) n = args.map(Number) as Matrix;
    else return null;
    m = [m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3], m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5]];
  }
  return m.every(Number.isFinite) ? m : null;
}

/** Translation, rotation, x-to-y skew and scale of a 2D matrix. */
function decompose([a, b, c, d, e, f]: Matrix): number[] | null {
  const scaleX = Math.hypot(a, b);
  const determinant = a * d - b * c;
  if (!scaleX || !determinant) return null;
  return [e, f, Math.atan2(b, a), (a * c + b * d) / determinant, scaleX, determinant / scaleX];
}

function mixMatrices(from: Call[], to: Call[]): TextMix | null {
  const first = matrixOf(from);
  const second = matrixOf(to);
  const a = first && decompose(first);
  const b = second && decompose(second);
  if (!a || !b) return null;
  // The short way around.
  if (b[2] - a[2] > Math.PI) a[2] += 2 * Math.PI;
  else if (a[2] - b[2] > Math.PI) b[2] += 2 * Math.PI;
  return (t) => {
    const [x, y, angle, skew, scaleX, scaleY] = a.map((value, i) => lerp(value, b[i], t));
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    return `matrix(${[cos * scaleX, sin * scaleX, (skew * cos - sin) * scaleY, (skew * sin + cos) * scaleY, x, y].map(round).join(', ')})`;
  };
}

export function matrix3dOf(calls: Call[]): Matrix3d | null {
  let m = translation(0, 0, 0);
  for (const call of calls) {
    const { name, args } = call;
    const flat = matrixOf([call]);
    const numbers = args.map(Number);
    let n: Matrix3d;
    if (flat) n = [flat[0], flat[1], 0, 0, flat[2], flat[3], 0, 0, 0, 0, 1, 0, flat[4], flat[5], 0, 1];
    else if (name === 'translate3d') n = translation(pixels(args[0]), pixels(args[1]), pixels(args[2]));
    else if (name === 'translatez') n = translation(0, 0, pixels(args[0]));
    else if (name === 'scale3d') n = scaling(numbers[0], numbers[1], numbers[2]);
    else if (name === 'scalez') n = scaling(1, 1, numbers[0]);
    else if (name === 'rotatex') n = rotation(1, 0, 0, radians(args[0]));
    else if (name === 'rotatey') n = rotation(0, 1, 0, radians(args[0]));
    else if (name === 'rotate3d') n = rotation(numbers[0], numbers[1], numbers[2], radians(args[3]));
    else if (name === 'perspective') n = isNone(args[0]) ? translation(0, 0, 0) : perspective(pixels(args[0]));
    else if (name === 'matrix3d' && args.length === 16) n = numbers;
    else return null;
    m = multiply(m, n);
  }
  return m.every(Number.isFinite) ? m : null;
}

function mixMatrices3d(from: Call[], to: Call[]): TextMix | null {
  const a = matrix3dOf(from);
  const b = a && matrix3dOf(to);
  const mix = b && mixMatrix3d(a, b);
  return (
    mix &&
    ((t) =>
      `matrix3d(${mix(t)
        .map((v) => Math.round(v * 1e6) / 1e6)
        .join(', ')})`)
  );
}

// Its inverse is what changes evenly.
function mixPerspective(from: string, to: string): TextMix | null {
  const [a, b] = [from, to].map((value) => (isNone(value) ? 0 : 1 / Math.max(pixels(value), 1)));
  if (!Number.isFinite(a) || !Number.isFinite(b)) return null;
  return (t) => {
    const inverse = lerp(a, b, t);
    return inverse > 0 ? `${round(1 / inverse)}px` : 'none';
  };
}

/** `transform`, `filter` and `backdrop-filter`: function by function, a missing one from its identity. */
export function mixFunctions(from: string, to: string, transform: boolean): TextMix | null {
  const a = callsOf(from);
  const b = callsOf(to);
  if (!a || !b || !(a.length + b.length)) return null;
  const parts: TextMix[] = [];
  const comma = transform ? ', ' : ' ';
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    let x = a[i] ?? identity(b[i]);
    let y = b[i] ?? identity(a[i]);
    if (transform && (x.name !== y.name || x.args.length !== y.args.length)) [x, y] = [inPlane(x), inPlane(y)];
    if (x.name === 'drop-shadow' && y.name === 'drop-shadow') [x, y] = [x, y].map((call) => ({ name: call.name, args: shadow(call.args, 3).tokens }));
    const isAlike = x.name === y.name && x.args.length === y.args.length;
    let args = isAlike ? x.args.map((arg, j) => mixToken(arg, y.args[j])) : [null];
    if (isAlike && x.name === 'perspective') args = [mixPerspective(x.args[0], y.args[0])];
    // About two axes, or between two matrices.
    if (x.name === 'matrix3d' || (x.name === 'rotate3d' && isAlike && x.args.slice(0, 3).some((arg, j) => Number(arg) !== Number(y.args[j])))) args = [null];
    if (!args.every((arg) => arg)) return transform ? (mixMatrices(a, b) ?? mixMatrices3d(a, b)) : null;
    parts.push((t) => `${x.name}(${args.map((arg) => arg(t)).join(comma)})`);
  }
  return (t) => parts.map((part) => part(t)).join(' ');
}

/** A position list, or null where a browser wouldn't mix the two either. */
export function mixPositions(from: string, to: string): TextMix | null {
  const early = interpolatePositionList(from, to, 0.25);
  return early === from ? null : (t) => interpolatePositionList(from, to, t);
}
