import { displayDensity } from './display-density';
import { offsetBox } from './geometry';
import { formPart_ } from './forms';
import { getMasonHost } from './host';
import { isMasonView_ } from './symbols';
import { flushStyleSyncs } from './style';

/** What `getComputedStyle` returns: each property as CSS text, read when asked for. */
export interface ComputedStyle {
  getPropertyValue(name: string): string;
  readonly [property: string]: any;
}

const SIDES = ['Top', 'Right', 'Bottom', 'Left'];
const UNITLESS = new Set(['opacity', 'zIndex', 'order', 'flexGrow', 'flexShrink', 'fontWeight', 'lineClamp', 'aspectRatio', 'lineHeight']);
const WEIGHTS: Record<string, string> = { thin: '100', extralight: '200', light: '300', normal: '400', medium: '500', semibold: '600', bold: '700', extrabold: '800', black: '900' };
// What an element starts with, where neither its style nor host's says.
const INITIAL: Record<string, string> = {
  position: 'static',
  opacity: '1',
  zIndex: 'auto',
  fontSize: '16px',
  fontWeight: '400',
  fontStyle: 'normal',
  lineHeight: 'normal',
  letterSpacing: 'normal',
  direction: 'ltr',
  visibility: 'visible',
  textAlign: 'start',
  textTransform: 'none',
  textDecoration: 'none',
  transform: 'none',
  filter: 'none',
  boxShadow: 'none',
  textShadow: 'none',
  clipPath: 'none',
  maskImage: 'none',
  backgroundImage: 'none',
  transitionProperty: 'all',
  transitionDuration: '0s',
  transitionDelay: '0s',
  transitionTimingFunction: 'ease',
  pointerEvents: 'auto',
  cursor: 'auto',
  userSelect: 'auto',
  isolation: 'auto',
  mixBlendMode: 'normal',
  containerType: 'normal',
  containerName: 'none',
  verticalAlign: 'baseline',
  borderCollapse: 'separate',
  borderSpacing: '0px',
  captionSide: 'top',
  tableLayout: 'auto',
  transformOrigin: '50% 50%',
  transformStyle: 'flat',
  backfaceVisibility: 'visible',
  perspective: 'none',
  perspectiveOrigin: '50% 50%',
};

const BLACK = 0xff000000;

const camelCase = (name: string) => name.trim().replace(/-+([a-z])/g, (_, letter: string) => letter.toUpperCase());

const px = (value: number) => `${+value.toFixed(3)}px`;

function colorText(argb: number): string {
  const [a, r, g, b] = [argb >>> 24, (argb >>> 16) & 255, (argb >>> 8) & 255, argb & 255];
  if (a === 255) return `rgb(${r}, ${g}, ${b})`;
  const short = Math.round((a / 255) * 100) / 100;
  return `rgba(${r}, ${g}, ${b}, ${Math.round(short * 255) === a ? short : +(a / 255).toFixed(3)})`;
}

function argbOf(value: any): number | undefined {
  if (typeof value === 'number') return value >>> 0;
  if (value?.argb !== undefined) return value.argb >>> 0;
  if (typeof value === 'string') {
    const parsed = getMasonHost().parseColor(value);
    return parsed ? parsed.argb >>> 0 : undefined;
  }
  return undefined;
}

function textColor(view: any): string {
  const sourceKey = getMasonHost().colorSourceKey;
  for (let at = view; at; at = at.parent) {
    // Set by a rule or by code, not inherited.
    if (sourceKey ? at.style?.[sourceKey] > 1 : at.style?.color !== undefined) return colorText(argbOf(at.style.color) ?? BLACK);
    // A button's text has a color of its own.
    if (at[formPart_] === 'button' && !at.constructor?.preflight) break;
  }
  return colorText(BLACK);
}

function colorValue(view: any, name: string): string {
  if (name === 'color') return textColor(view);
  const own = argbOf(view.style?.[name]) ?? (name === 'backgroundColor' ? argbOf(view._styleHelper?.backgroundColor) : undefined);
  if (own !== undefined) return colorText(own);
  return name === 'backgroundColor' ? 'rgba(0, 0, 0, 0)' : textColor(view);
}

function usedValue(view: any, name: string): string | undefined {
  if (name === 'width' || name === 'height') {
    const { width, height, border, padding } = offsetBox(view);
    const across = name === 'width';
    if ((!width && !height) || computed(view, 'display') === 'inline') return 'auto';
    const content = view._styleHelper?.boxSizing === 'content-box';
    const [a, b] = across ? [1, 3] : [0, 2];
    return px((across ? width : height) - (content ? border[a] + border[b] + padding[a] + padding[b] : 0));
  }
  const side = SIDES.findIndex((s) => name === `padding${s}` || name === `border${s}Width` || name === `margin${s}`);
  if (side < 0) return undefined;
  if (name.startsWith('margin')) return px((view[`effective${name[0].toUpperCase()}${name.slice(1)}`] ?? 0) / displayDensity());
  const box = offsetBox(view);
  return px((name.startsWith('padding') ? box.padding : box.border)[side]);
}

function asText(name: string, value: any, fromHelper = false): string | undefined {
  if (value === undefined || value === null || value === '' || Number.isNaN(value)) return undefined;
  if (typeof value === 'string') return name === 'fontWeight' ? (WEIGHTS[value] ?? value) : value;
  if (typeof value === 'number') return UNITLESS.has(name) ? String(value) : px(fromHelper && name === 'letterSpacing' ? value / displayDensity() : value);
  if (typeof value === 'boolean') return String(value);
  if (typeof value.value === 'number') return value.unit === '%' ? `${+(value.value * 100).toFixed(3)}%` : px(!fromHelper && value.unit === 'px' ? value.value / displayDensity() : value.value);
  if (typeof value.css === 'string') return value.css;
  return undefined;
}

const SHORTHANDS: Record<string, (part: (name: string) => string) => string> = {
  overflow: (part) => (part('overflowX') === part('overflowY') ? part('overflowX') : `${part('overflowX')} ${part('overflowY')}`),
  padding: (part) => sides(SIDES.map((s) => part(`padding${s}`))),
  margin: (part) => sides(SIDES.map((s) => part(`margin${s}`))),
  scrollPadding: (part) => sides(SIDES.map((s) => part(`scrollPadding${s}`))),
  scrollMargin: (part) => sides(SIDES.map((s) => part(`scrollMargin${s}`))),
  borderWidth: (part) => sides(SIDES.map((s) => part(`border${s}Width`))),
};

function sides([top, right, bottom, left]: string[]): string {
  if (right !== left) return `${top} ${right} ${bottom} ${left}`;
  return top !== bottom ? `${top} ${right} ${bottom}` : top !== right ? `${top} ${right}` : top;
}

function computed(view: any, name: string): string {
  if (SHORTHANDS[name]) return SHORTHANDS[name]((part) => computed(view, part));
  if (name === 'color' || name.endsWith('Color')) return colorValue(view, name);
  if (name === 'overflowX' || name === 'overflowY') {
    const style = view._styleHelper ?? {};
    const [own = 'visible', other = 'visible'] = name === 'overflowX' ? [style.overflowX, style.overflowY] : [style.overflowY, style.overflowX];
    // A box that scrolls one way can't show what's outside it the other way.
    return own === 'visible' && other !== 'visible' && other !== 'clip' ? 'auto' : own;
  }
  if (name === 'direction') {
    let at = view;
    while (at && !['ltr', 'rtl'].includes(at._styleHelper?.direction)) at = at.parent;
    return at?._styleHelper.direction ?? INITIAL.direction;
  }
  const used = usedValue(view, name);
  if (used !== undefined) return used;
  if (name === 'zIndex' && !(view._styleHelper?.hasZIndex ?? view.style?.zIndex !== undefined)) return INITIAL.zIndex;
  // Host keeps the opacity, transitions and the like; the rest is in the element's own style.
  let value: any;
  try {
    value = view[isMasonView_] ? view._styleHelper?.[name] : undefined;
  } catch (_) {}
  return (name === 'fontSize' && !value ? undefined : asText(name, value, true)) ?? asText(name, view.style?.[name]) ?? INITIAL[name] ?? '';
}

/**
 * The style an element ended up with, as CSS text. Sizes, paddings, borders and margins are the
 * ones laid out, in px. A transform reads back as written, not as a matrix.
 */
export function getComputedStyle(element: any, pseudoElement?: string | null): ComputedStyle {
  const slot = /^::?(before|after)$/.exec(pseudoElement ?? '')?.[1];
  if (slot && element) element = element[`_${slot}`] ?? { style: {} };
  if (!element?.style) throw new TypeError('getComputedStyle needs an element');
  const getPropertyValue = (name: string): string => {
    flushStyleSyncs();
    return name.startsWith('--') ? String(element.style.getCssVariable?.(name) ?? '') : computed(element, camelCase(name));
  };
  return new Proxy({ getPropertyValue } as ComputedStyle, {
    get: (target, name) => (typeof name === 'string' && name !== 'getPropertyValue' && name !== 'then' && name !== 'toJSON' ? getPropertyValue(name) : target[name as string]),
    set: () => {
      throw new TypeError('A computed style is read-only');
    },
  });
}
