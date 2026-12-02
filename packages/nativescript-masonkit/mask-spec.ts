import { tokenizeCss } from './css-shorthands';
import type { WindowsMaskContext } from './mask';
import { expandColorStops, repeatStops, resolveStopPositions } from './gradient-stops';

// The JSON Css.SetMask and Css.SetBorderImage take on Windows and Linux. mask-* layers and
// clip-path go as written for mason-core to parse; the 9-slice parts are still resolved here.

/** px plus a percentage of whatever the value resolves against. */
type Len = [px: number, pct: number];

type GradientStops = { s: number[]; rp?: 1; p?: Array<number | null>; l?: Array<number | null> };
type WindowsImage = { t: 'img'; src: string } | ({ t: 'lin'; a: number; k?: [number, number] } & GradientStops) | ({ t: 'rad'; c: [number, number]; r: [number, number]; ci?: number; cr?: number } & GradientStops) | { t: 'con'; a: number; c: [number, number]; s: number[] };

const REPEAT: Record<string, number> = { repeat: 0, 'no-repeat': 1, space: 2, round: 3, stretch: 4 };

function layerList(value: string | undefined): string[] {
  if (!value) return [];
  const parts: string[] = [''];
  let tokens: string[];
  try {
    tokens = tokenizeCss(value);
  } catch {
    return [];
  }
  for (const token of tokens) {
    if (token === ',') parts.push('');
    else parts[parts.length - 1] += (parts[parts.length - 1] ? ' ' : '') + token;
  }
  return parts.map((p) => p.trim());
}

function len(token: string | undefined, ctx: WindowsMaskContext): Len | null {
  if (token == null) return null;
  const t = token.trim().toLowerCase();
  if (t.endsWith('%')) {
    const n = parseFloat(t);
    return Number.isFinite(n) ? [0, n] : null;
  }
  if (/^[+-]?(\d+\.?\d*|\.\d+)$/.test(t)) return [parseFloat(t), 0];
  const px = ctx.length(t);
  return px == null || !Number.isFinite(px) ? null : [px, 0];
}

/** The text inside url(...), unquoted. */
export function urlOf(token: string): string | null {
  const m = /^url\(\s*([\s\S]*?)\s*\)$/i.exec(token.trim());
  if (!m) return null;
  let inner = m[1];
  if ((inner.startsWith('"') && inner.endsWith('"')) || (inner.startsWith("'") && inner.endsWith("'"))) inner = inner.slice(1, -1);
  return inner;
}

function flatStops(offsets: number[], colors: number[]): number[] {
  const out: number[] = [];
  for (let i = 0; i < colors.length; i++) out.push(offsets[i], colors[i] >>> 0);
  return out;
}

function positionFraction(token: string, axis: 'x' | 'y'): number | null {
  if (token === 'center') return 0.5;
  if (token === (axis === 'x' ? 'left' : 'top')) return 0;
  if (token === (axis === 'x' ? 'right' : 'bottom')) return 1;
  if (token.endsWith('%')) {
    const n = parseFloat(token);
    return Number.isFinite(n) ? n / 100 : null;
  }
  return null;
}

function parseConic(value: string, ctx: WindowsMaskContext): WindowsImage | null {
  const m = /conic-gradient\s*\(([\s\S]*)\)\s*$/i.exec(value.trim());
  if (!m) return null;
  const parts = layerList(m[1]);
  let head = parts[0] ?? '';
  let start = 0;
  let from = 0;
  let cx = 0.5;
  let cy = 0.5;
  if (/^(from\s|at\s|in\s)/i.test(head)) {
    start = 1;
    const fromMatch = /from\s+(-?[\d.]+)(deg|rad|turn|grad)?/i.exec(head);
    if (fromMatch) from = angleDegrees(parseFloat(fromMatch[1]), fromMatch[2] ?? 'deg');
    const atMatch = /\bat\s+(.+)$/i.exec(head);
    if (atMatch) {
      const tokens = atMatch[1].trim().toLowerCase().split(/\s+/);
      let x: number | null = null;
      let y: number | null = null;
      for (const t of tokens) {
        if ((t === 'top' || t === 'bottom') && y == null) y = positionFraction(t, 'y');
        else if (x == null) x = positionFraction(t, 'x');
        else if (y == null) y = positionFraction(t, 'y');
      }
      cx = x ?? 0.5;
      cy = y ?? 0.5;
    }
    head = '';
  }
  const colors: number[] = [];
  const positions: Array<number | null> = [];
  for (const stop of expandColorStops(parts.slice(start))) {
    const pos = /\s+(-?[\d.]+)(%|deg|rad|turn|grad)\s*$/i.exec(stop);
    const color = ctx.color(pos ? stop.slice(0, pos.index).trim() : stop);
    if (color == null) continue;
    colors.push(color >>> 0);
    positions.push(pos ? (pos[2] === '%' ? parseFloat(pos[1]) / 100 : angleDegrees(parseFloat(pos[1]), pos[2]) / 360) : null);
  }
  if (!colors.length) return null;
  const offsets = resolveStopPositions(positions);
  const stops = /^\s*repeating-/i.test(value) ? repeatStops(offsets, colors) : { offsets, colors };
  return { t: 'con', a: from, c: [cx, cy], s: flatStops(stops.offsets, stops.colors) };
}

function angleDegrees(n: number, unit: string): number {
  switch (unit.toLowerCase()) {
    case 'rad':
      return (n * 180) / Math.PI;
    case 'turn':
      return n * 360;
    case 'grad':
      return n * 0.9;
    default:
      return n;
  }
}

function gradientStops(g: { offsets: number[]; colors: number[]; positions?: Array<number | null>; lengths?: Array<number | null> }, repeating: boolean): GradientStops {
  const out: GradientStops = { s: flatStops(g.offsets, g.colors) };
  if (repeating) out.rp = 1;
  if (g.lengths && g.positions) {
    out.p = g.positions;
    out.l = g.lengths;
  }
  return out;
}

/** One mask/border image, or null for `none` and anything that can't be drawn. */
export function encodeImage(token: string, ctx: WindowsMaskContext): WindowsImage | null {
  const t = token.trim();
  if (!t || t.toLowerCase() === 'none') return null;
  const url = urlOf(t);
  if (url != null) return url ? { t: 'img', src: ctx.source(url) } : null;
  if (/^(repeating-)?conic-gradient\(/i.test(t)) return parseConic(t, ctx);
  const repeating = /^repeating-/i.test(t);
  if (/^(repeating-)?radial-gradient\(/i.test(t)) {
    const g = ctx.radial(t);
    if (!g || !g.colors.length) return null;
    return { t: 'rad', c: [g.cx, g.cy], r: [g.rx, g.ry], ...(g.circle != null && { ci: g.circle }), ...(g.circleRadius != null && { cr: g.circleRadius }), ...gradientStops(g, repeating) };
  }
  if (/^(repeating-)?linear-gradient\(/i.test(t)) {
    const g = ctx.linear(t);
    if (!g || !g.colors.length) return null;
    return { t: 'lin', a: g.angle, ...(g.corner && { k: g.corner }), ...gradientStops(g, repeating) };
  }
  return null;
}

/** The 9-slice part of mask-border or border-image, or null when it has no image. */
export function encodeNineSlice(parts: { source: string; slice: string; width: string; outset: string; repeat: string; mode?: string }, ctx: WindowsMaskContext, defaults: { width: 'auto' | 'border' }): Record<string, unknown> | null {
  const image = encodeImage(parts.source, ctx);
  if (!image) return null;
  const sliceTokens = parts.slice.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const fill = sliceTokens.includes('fill');
  const nums = sliceTokens.filter((t) => t !== 'fill');
  const [s1 = '0', s2 = s1, s3 = s1, s4 = s2] = nums;
  const sl: number[] = [];
  for (const s of [s1, s2, s3, s4]) sl.push(parseFloat(s) || 0, s.endsWith('%') ? 1 : 0);
  const widthTokens = parts.width.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const [w1 = defaults.width === 'auto' ? 'auto' : '1', w2 = w1, w3 = w1, w4 = w2] = widthTokens;
  const w: number[] = [];
  for (const t of [w1, w2, w3, w4]) {
    if (t === 'auto') w.push(2, 0, 0);
    else if (/^[+]?(\d+\.?\d*|\.\d+)$/.test(t)) w.push(0, parseFloat(t), 0);
    else w.push(1, ...(len(t, ctx) ?? [0, 0]));
  }
  const outsetTokens = parts.outset.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const [o1 = '0', o2 = o1, o3 = o1, o4 = o2] = outsetTokens;
  const o: number[] = [];
  for (const t of [o1, o2, o3, o4]) {
    if (/^[+]?(\d+\.?\d*|\.\d+)$/.test(t)) o.push(0, parseFloat(t));
    else o.push(1, ctx.length(t) ?? 0);
  }
  const [rx = 'stretch', ry = rx] = parts.repeat.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return { i: image, sl, f: fill, w, o, r: [REPEAT[rx] ?? 4, REPEAT[ry] ?? 4], lum: parts.mode?.trim().toLowerCase() === 'luminance' };
}

function maskBorderOf(css: ReadonlyMap<string, string>, ctx: WindowsMaskContext): Record<string, unknown> | null {
  const source = css.get('mask-border-source');
  if (!source) return null;
  return encodeNineSlice(
    {
      source,
      slice: css.get('mask-border-slice') ?? '0',
      width: css.get('mask-border-width') ?? 'auto',
      outset: css.get('mask-border-outset') ?? '0',
      repeat: css.get('mask-border-repeat') ?? 'stretch',
      mode: css.get('mask-border-mode') ?? 'alpha',
    },
    ctx,
    { width: 'auto' },
  );
}

const MASK_LONGHANDS = ['mask-image', 'mask-size', 'mask-position', 'mask-repeat', 'mask-origin', 'mask-clip', 'mask-mode', 'mask-composite'];

/**
 * mask-*, clip-path and mask-border longhands as the JSON Css.SetMask takes, or '' for none.
 * The mask layer longhands and clip-path go as written; mason-core parses them natively.
 */
export function encodeWindowsMask(css: ReadonlyMap<string, string>, ctx: WindowsMaskContext): string {
  const spec: Record<string, unknown> = {};
  const image = (css.get('mask-image') ?? '').trim();
  if (image && image.toLowerCase() !== 'none') spec.m = MASK_LONGHANDS.map((name) => (css.get(name) ?? '').trim());
  const clip = (css.get('clip-path') ?? '').trim();
  if (clip && clip.toLowerCase() !== 'none') spec.cp = clip;
  const border = maskBorderOf(css, ctx);
  if (border) spec.mb = border;
  return Object.keys(spec).length ? JSON.stringify(spec) : '';
}

const BORDER_IMAGE_REPEAT = new Set(['stretch', 'repeat', 'round', 'space']);

/** The border-image shorthand as the JSON Css.SetBorderImage takes, or '' for none. */
export function encodeWindowsBorderImage(value: string, ctx: WindowsMaskContext): string {
  let tokens: string[];
  try {
    tokens = tokenizeCss(value.trim());
  } catch {
    return '';
  }
  let source = '';
  const groups: string[][] = [[]];
  const repeat: string[] = [];
  for (const token of tokens) {
    const lower = token.toLowerCase();
    if (token === '/') groups.push([]);
    else if (BORDER_IMAGE_REPEAT.has(lower)) repeat.push(lower);
    else if (!source && (lower === 'none' || /^[a-z-]+\(/i.test(token))) source = token;
    else groups[groups.length - 1].push(token);
  }
  if (!source) return '';
  const [slice, width, outset] = groups.map((g) => g.join(' '));
  const nine = encodeNineSlice({ source, slice: slice || '100%', width: width || '', outset: outset || '0', repeat: repeat.join(' ') || 'stretch' }, ctx, { width: 'border' });
  return nine ? JSON.stringify({ mb: nine }) : '';
}

/** Longhands that feed Css.SetMask. */
export const WINDOWS_MASK_PROPERTIES = new Set(['mask-image', 'mask-size', 'mask-position', 'mask-repeat', 'mask-origin', 'mask-clip', 'mask-mode', 'mask-composite', 'clip-path', 'mask-border-source', 'mask-border-slice', 'mask-border-width', 'mask-border-outset', 'mask-border-repeat', 'mask-border-mode']);

export type { WindowsMaskContext };
