import { cssUnits } from './units';

export type Dip = number;
export type LengthDipUnit = { readonly value: number; readonly unit: 'dip' };
export type LengthPxUnit = { readonly value: number; readonly unit: 'px' };
export type LengthDppxUnit = { readonly value: number; readonly unit: 'dppx' };
export type LengthPercentUnit = { readonly value: number; readonly unit: '%' };
export type LengthType = 'auto' | Dip | LengthDipUnit | LengthPxUnit | LengthDppxUnit | LengthPercentUnit | string;

export type Length = Dip | LengthDipUnit | LengthPxUnit | LengthDppxUnit | LengthPercentUnit | `${number}px` | `${number}%` | `${number}dip` | `${number}dppx`;
export type LengthAuto = Length | 'auto';
export type ListStyleType = 'none' | 'custom' | 'disc' | 'circle' | 'square' | 'decimal' | 'decimal-leading-zero' | 'lower-alpha' | 'lower-latin' | 'upper-alpha' | 'upper-latin' | 'lower-roman' | 'upper-roman' | 'lower-greek';
export type SizeLimit = LengthAuto | 'min-content' | 'max-content' | 'fit-content' | `fit-content(${string})` | 'stretch';
export type DimensionKeyword = 'min-content' | 'max-content' | 'fit-content' | 'stretch' | 'content' | `fit-content(${string})`;
export type DimensionLength = LengthAuto | DimensionKeyword;
export type SizeLength = { width: Length; height: Length };
export type Position = 'static' | 'relative' | 'absolute' | 'fixed' | 'sticky';
export type Display = 'none' | 'flex' | 'grid' | 'block' | 'inline' | 'inline-block' | 'inline-flex' | 'inline-grid' | 'grid-lanes' | 'inline-grid-lanes' | 'contents' | 'table' | 'inline-table' | 'table-header-group' | 'table-row-group' | 'table-footer-group' | 'table-row' | 'table-cell' | 'table-caption' | 'table-column' | 'table-column-group';
export type BoxSizing = 'border-box' | 'content-box';
export type Overflow = 'visible' | 'hidden' | 'scroll' | 'clip' | 'auto';
export type FlexWrap = 'nowrap' | 'no-wrap' | 'wrap' | 'wrap-reverse' | 'balance' | 'balance-reverse';
export type FlexDirection = 'column' | 'row' | 'column-reverse' | 'row-reverse';
export type GapTypeUnit = 'px' | 'dip' | '%';
export type Gap = Length | 'normal' | `${string}${GapTypeUnit} ${string}${GapTypeUnit}`;
export type AlignItems = 'normal' | 'flex-start' | 'flex-end' | 'start' | 'end' | 'center' | 'baseline' | 'stretch';
export type AlignSelf = AlignItems;
export type AlignContent = 'normal' | 'flex-start' | 'flex-end' | 'start' | 'end' | 'center' | 'stretch' | 'space-between' | 'space-around' | 'space-evenly';
export type JustifyItems = AlignItems;
export type JustifySelf = AlignSelf;
export type JustifyContent = AlignContent;
export type GridAutoFlow = 'row' | 'column' | 'row dense' | 'column dense' | 'dense';
export type GridLanesDirection = 'normal' | 'row' | 'column';
export type VerticalAlign = 'baseline' | 'sub' | 'super' | 'text-top' | 'text-bottom' | 'middle' | 'top' | 'bottom' | Length | number;
export type Float = 'left' | 'right' | 'none';
export type Clear = 'left' | 'right' | 'both' | 'none';

export interface ElementDefaults {
  bytes: Uint8Array;
  fontFamily?: string;
}

const CSS_WIDE_KEYWORDS = new Set(['initial', 'inherit', 'unset', 'revert', 'revert-layer']);

function isCssWideKeyword(value: unknown): boolean {
  return typeof value === 'string' && CSS_WIDE_KEYWORDS.has(value);
}

/** Pure CSS length equality helper. */
export function lengthEquals(a: any, b: any): boolean {
  if (a == 'auto' || isCssWideKeyword(a)) {
    return b == 'auto' || isCssWideKeyword(b);
  }
  if (b == 'auto' || isCssWideKeyword(b)) {
    return false;
  }
  if (typeof a === 'number') {
    if (typeof b === 'number') return a == b;
    if (!b) return false;
    return b.unit == 'dip' && a == b.value;
  }
  if (typeof b === 'number') {
    return a ? a.unit == 'dip' && a.value == b : false;
  }
  if (!a || !b) return false;
  return a.value == b.value && a.unit == b.unit;
}

/** Pure CSS length stringifier. */
export function lengthToString(length: any): string {
  if (length == 'auto' || isCssWideKeyword(length)) {
    return 'auto';
  }
  if (typeof length === 'number') {
    return length.toString();
  }
  if (!length || typeof length !== 'object') {
    return String(length ?? '');
  }
  let val = length.value;
  if (length.unit === '%') {
    val *= 100;
  }
  return val + length.unit;
}

const STRICT_NUMBER_RE = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i;

function parseStrictFinite(raw: string, original: unknown): number {
  const trimmed = raw.trim();
  if (!STRICT_NUMBER_RE.test(trimmed)) throw new Error(`Invalid value: ${original}`);
  const value = Number(trimmed);
  if (!Number.isFinite(value)) throw new Error(`Invalid value: ${original}`);
  return value;
}

/** Pure CSS length parser (dppx, px, dip, rem, auto, numbers). */
export function parseLength(fromValue: any): any {
  if (fromValue === 'auto') return 'auto';
  if (typeof fromValue === 'string') {
    const stringValue = fromValue.trim();
    const lower = stringValue.toLowerCase();
    if (lower.endsWith('dppx')) {
      const value = parseStrictFinite(stringValue.slice(0, -4), fromValue);
      return { unit: 'dppx', value };
    }
    if (lower.endsWith('rem')) {
      const rem = parseStrictFinite(stringValue.slice(0, -3), fromValue);
      return rem * cssUnits.rootFontSize;
    }
    if (lower.endsWith('px')) {
      const value = parseStrictFinite(stringValue.slice(0, -2), fromValue);
      return { unit: 'px', value };
    }
    if (lower.endsWith('dip')) {
      const value = parseStrictFinite(stringValue.slice(0, -3), fromValue);
      return { unit: 'dip', value };
    }
    return parseStrictFinite(stringValue, fromValue);
  }
  return fromValue;
}

/** Pure CSS length-or-percentage parser. */
export function parsePercentLength(fromValue: any): any {
  if (fromValue === 'auto') return 'auto';
  if (typeof fromValue === 'string') {
    const stringValue = fromValue.trim();
    if (stringValue.endsWith('%')) {
      const value = parseStrictFinite(stringValue.slice(0, -1), fromValue) / 100;
      return { unit: '%', value };
    }
    return parseLength(stringValue);
  }
  return fromValue;
}
