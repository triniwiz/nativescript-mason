import { tokenizeCss } from './css-shorthands';

export type KeyframeInterpolate = (from: string, to: string, t: number) => string;

export interface KeyframeTrack<TProp = any> {
  property: TProp;
  interpolate: KeyframeInterpolate;
  /** [time in ms from the start of an iteration, value]; time-ordered. */
  stops: [number, string][];
}

// ---------------------------------------------------------------------------------------------
// Interpolation

interface Component {
  number?: number;
  unit?: string;
  keyword?: string;
}

const NUMERIC = /^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)([a-z]+|%)?$/i;

function component(token: string): Component {
  const match = NUMERIC.exec(token);
  return match ? { number: parseFloat(match[1]), unit: match[2] ?? '' } : { keyword: token };
}

function format(c: Component): string {
  if (c.keyword !== undefined) {
    return c.keyword;
  }
  return `${Math.round(c.number! * 10000) / 10000}${c.unit}`;
}

function mix(a: Component, b: Component, t: number): Component | null {
  if (a.number === undefined || b.number === undefined) {
    return a.keyword === b.keyword ? a : null;
  }
  // A unitless 0 takes the other side's unit, as `0` does in CSS lengths.
  const unit = a.unit || (a.number === 0 ? b.unit : a.unit);
  const otherUnit = b.unit || (b.number === 0 ? unit : b.unit);
  if (unit !== otherUnit) {
    return null;
  }
  return { number: a.number + (b.number - a.number) * t, unit };
}

/** Layers of a list-valued property, each split into whitespace tokens. */
function layers(value: string): string[][] {
  const result: string[][] = [[]];
  for (const token of tokenizeCss(value)) {
    if (token === ',') {
      result.push([]);
    } else {
      result[result.length - 1].push(token);
    }
  }
  return result;
}

const POSITION_KEYWORD: Record<string, number> = { left: 0, top: 0, center: 50, right: 100, bottom: 100 };
const VERTICAL = new Set(['top', 'bottom']);
const HORIZONTAL = new Set(['left', 'right']);

/** One `<position>` as [x, y], or null for the 3- and 4-value edge-offset forms. */
function position(tokens: string[]): [Component, Component] | null {
  const read = (token: string): Component => (token in POSITION_KEYWORD ? { number: POSITION_KEYWORD[token], unit: '%' } : component(token));
  if (tokens.length === 1) {
    return VERTICAL.has(tokens[0]) ? [read('center'), read(tokens[0])] : [read(tokens[0]), read('center')];
  }
  if (tokens.length === 2) {
    const [a, b] = tokens;
    return VERTICAL.has(a) || HORIZONTAL.has(b) ? [read(b), read(a)] : [read(a), read(b)];
  }
  return null;
}

/** One `<bg-size>` as [width, height]; `cover` and `contain` stay single keywords. */
function size(tokens: string[]): Component[] | null {
  if (tokens.length === 1) {
    return tokens[0] === 'cover' || tokens[0] === 'contain' ? [{ keyword: tokens[0] }] : [component(tokens[0]), { keyword: 'auto' }];
  }
  return tokens.length === 2 ? tokens.map(component) : null;
}

function listInterpolator(parse: (tokens: string[]) => Component[] | null): KeyframeInterpolate {
  return (from, to, t) => {
    const a = layers(from).map(parse);
    const b = layers(to).map(parse);
    // Values that can't be mixed flip halfway, as CSS does for discrete animation.
    const discrete = () => (t < 0.5 ? from : to);
    if (a.length !== b.length) {
      return discrete();
    }
    const out: string[] = [];
    for (let i = 0; i < a.length; i++) {
      const x = a[i];
      const y = b[i];
      if (!x || !y || x.length !== y.length) {
        return discrete();
      }
      const mixed = x.map((c, j) => mix(c, y[j], t));
      if (mixed.some((c) => c === null)) {
        return discrete();
      }
      out.push(mixed.map((c) => format(c!)).join(' '));
    }
    return out.join(', ');
  };
}

/** Interpolates `<position>` lists (`mask-position`, `background-position`). */
export const interpolatePositionList: KeyframeInterpolate = listInterpolator(position);

/** Interpolates `<bg-size>` lists (`mask-size`, `background-size`). */
export const interpolateSizeList: KeyframeInterpolate = listInterpolator(size);

// ---------------------------------------------------------------------------------------------
// Timing

export function cubicBezier(x1: number, y1: number, x2: number, y2: number): (t: number) => number {
  const sample = (a1: number, a2: number, s: number) => ((1 - 3 * a2 + 3 * a1) * s + (3 * a2 - 6 * a1)) * s * s + 3 * a1 * s;
  const slope = (a1: number, a2: number, s: number) => 3 * (1 - 3 * a2 + 3 * a1) * s * s + 2 * (3 * a2 - 6 * a1) * s + 3 * a1;
  return (t) => {
    if (t <= 0 || t >= 1) {
      return t;
    }
    // Newton's method for the curve parameter at x = t, then bisection if it stalls.
    let s = t;
    for (let i = 0; i < 8; i++) {
      const error = sample(x1, x2, s) - t;
      if (Math.abs(error) < 1e-6) {
        return sample(y1, y2, s);
      }
      const d = slope(x1, x2, s);
      if (Math.abs(d) < 1e-6) {
        break;
      }
      s -= error / d;
    }
    let lo = 0;
    let hi = 1;
    s = t;
    for (let i = 0; i < 30; i++) {
      const x = sample(x1, x2, s);
      if (Math.abs(x - t) < 1e-6) {
        break;
      }
      if (x < t) {
        lo = s;
      } else {
        hi = s;
      }
      s = (lo + hi) / 2;
    }
    return sample(y1, y2, s);
  };
}

const NAMED_CURVES: Record<string, [number, number, number, number]> = {
  ease: [0.25, 0.1, 0.25, 1],
  easeIn: [0.42, 0, 1, 1],
  easeOut: [0, 0, 0.58, 1],
  easeInOut: [0.42, 0, 0.58, 1],
};

/** Keyframe curve as an easing function; `linear`, `spring` and unknown curves are linear. */
export function easing(curve: any): (t: number) => number {
  if (curve && typeof curve === 'object' && typeof curve.x1 === 'number') {
    return cubicBezier(curve.x1, curve.y1, curve.x2, curve.y2);
  }
  const named = NAMED_CURVES[curve];
  return named ? cubicBezier(...named) : (t) => t;
}

/**
 * The value of [track] at [time] ms into an iteration of [total] ms. [curveAt] gives the timing
 * function of the interval starting at a time. A missing first or last keyframe uses [base], the
 * element's own value, as CSS does.
 */
export function sampleTrack(track: Pick<KeyframeTrack, 'interpolate' | 'stops'>, base: string, total: number, time: number, curveAt: (start: number) => (t: number) => number): string {
  const stops = track.stops;
  const points: [number, string][] = [];
  if (stops[0][0] > 0) {
    points.push([0, base]);
  }
  points.push(...stops);
  if (stops[stops.length - 1][0] < total) {
    points.push([total, base]);
  }
  if (time <= points[0][0]) {
    return points[0][1];
  }
  for (let i = 1; i < points.length; i++) {
    const [end, to] = points[i];
    if (time <= end) {
      const [start, from] = points[i - 1];
      const span = end - start;
      const t = span > 0 ? curveAt(start)((time - start) / span) : 1;
      return track.interpolate(from, to, t);
    }
  }
  return points[points.length - 1][1];
}

export const nextFrame: (callback: () => void) => unknown = typeof requestAnimationFrame === 'function' ? (callback) => requestAnimationFrame(callback) : (callback) => setTimeout(callback, 16);

export function interpolateNumber(from: string, to: string, t: number): string {
  const a = parseFloat(from) || 0;
  const b = parseFloat(to) || 0;
  return String(a + (b - a) * t);
}

/** Splits transform objects on desktop keyframe segments into flat scaleX/scaleY/translateX/translateY/rotate keys. */
export function splitKeyframeTransforms(segments: any[]): void {
  for (const segment of segments) {
    if (segment.rotate && typeof segment.rotate === 'object') segment.rotate = segment.rotate.z ?? 0;
    if (segment.scale && typeof segment.scale === 'object') {
      segment.scaleX = segment.scale.x;
      segment.scaleY = segment.scale.y;
      delete segment.scale;
    }
    if (segment.translate && typeof segment.translate === 'object') {
      segment.translateX = segment.translate.x;
      segment.translateY = segment.translate.y;
      delete segment.translate;
    }
  }
}
