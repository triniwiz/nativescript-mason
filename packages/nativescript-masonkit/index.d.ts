import { Color, CoreTypes, ItemsSource, KeyedTemplate, Template } from '@nativescript/core';

import { TextBase, ViewBase } from './common';
import { LengthPercentage } from '@nativescript/core/css/parser';

import type { DOMRect } from './dom-rect';
import type { ValidityState } from './form-validity';

export type InputType = 'text' | 'password' | 'email' | 'number' | 'tel' | 'url' | 'search' | 'date' | 'time' | 'datetime-local' | 'month' | 'week' | 'color' | 'checkbox' | 'radio' | 'button' | 'submit' | 'reset' | 'file' | 'range' | 'hidden';

/**
 * A CSS length. `px` is a CSS pixel — the same size as a dip, exactly as on the
 * web — and a bare number is also dip. `dppx` is the escape hatch for a literal
 * device pixel; note this differs from `@nativescript/core`, where `px` itself
 * means a device pixel.
 */
export type Length = CoreTypes.dip | CoreTypes.LengthDipUnit | CoreTypes.LengthPxUnit | CoreTypes.LengthPercentUnit | `${number}px` | `${number}%` | `${number}dip` | `${number}dppx`;

export type LengthAuto = CoreTypes.dip | CoreTypes.LengthDipUnit | CoreTypes.LengthPxUnit | CoreTypes.LengthPercentUnit | 'auto' | `${number}px` | `${number}%` | `${number}dip` | `${number}dppx`;

/** `min-` and `max-` sizes also take the sizing keywords. */
export type ListStyleType = 'none' | 'custom' | 'disc' | 'circle' | 'square' | 'decimal' | 'decimal-leading-zero' | 'lower-alpha' | 'lower-latin' | 'upper-alpha' | 'upper-latin' | 'lower-roman' | 'upper-roman' | 'lower-greek';

export type SizeLimit = LengthAuto | 'min-content' | 'max-content' | 'fit-content' | `fit-content(${string})` | 'stretch';

export type DimensionKeyword = 'min-content' | 'max-content' | 'fit-content' | 'stretch' | 'content' | `fit-content(${string})`;

export type DimensionLength = LengthAuto | DimensionKeyword;

export type SizeLength = { width: Length; height: Length };

export type Position = 'static' | 'relative' | 'absolute' | 'fixed' | 'sticky';

export type Display = 'none' | 'flex' | 'grid' | 'block' | 'inline' | 'inline-block' | 'inline-flex' | 'inline-grid' | 'grid-lanes' | 'inline-grid-lanes' | 'contents' | 'table' | 'inline-table' | 'table-header-group' | 'table-row-group' | 'table-footer-group' | 'table-row' | 'table-cell' | 'table-caption' | 'table-column' | 'table-column-group';

export type MixBlendMode = 'normal' | 'multiply' | 'screen' | 'overlay' | 'darken' | 'lighten' | 'color-dodge' | 'color-burn' | 'hard-light' | 'soft-light' | 'difference' | 'exclusion' | 'hue' | 'saturation' | 'color' | 'luminosity';

export type BoxSizing = 'border-box' | 'content-box';

export type Overflow = 'visible' | 'hidden' | 'scroll' | 'clip' | 'auto';

export type FlexWrap = 'nowrap' | 'no-wrap' | 'wrap' | 'wrap-reverse' | 'balance' | 'balance-reverse';

export type FlexDirection = 'column' | 'row' | 'column-reverse' | 'row-reverse';

export type GapTypeUnit = `px` | 'dip' | '%';

export type Gap = Length | 'normal' | `${string}${GapTypeUnit} ${string}${GapTypeUnit}`;

export type AlignItems = 'normal' | 'flex-start' | 'flex-end' | 'start' | 'end' | 'center' | 'baseline' | 'stretch';

export type AlignSelf = 'normal' | 'flex-start' | 'flex-end' | 'start' | 'end' | 'center' | 'baseline' | 'stretch';

export type AlignContent = 'normal' | 'flex-start' | 'flex-end' | 'start' | 'end' | 'center' | 'stretch' | 'space-between' | 'space-around' | 'space-evenly';

export type JustifyItems = AlignItems;

export type JustifySelf = AlignSelf;

export type JustifyContent = AlignContent;

export type GridAutoFlow = 'row' | 'column' | 'row dense' | 'column dense' | 'dense';

export type GridLanesDirection = 'normal' | 'row' | 'column';

export type VerticalAlign = 'baseline' | 'sub' | 'super' | 'text-top' | 'text-bottom' | 'middle' | 'top' | 'bottom' | Length | number;

export type Float = 'left' | 'right' | 'none';

export type Clear = 'left' | 'right' | 'both' | 'none';

declare module '@nativescript/core/ui/styling/style' {
  interface Style {
    boxSizing: BoxSizing;
    display: Display;
    position: Position;
    flexDirection: FlexDirection;
    flexWrap: FlexWrap;
    flex: string | 'auto' | 'none' | number | 'initial';
    flexFlow: string;
    minWidth: SizeLimit;
    minHeight: SizeLimit;
    width: DimensionLength;
    height: DimensionLength;
    maxWidth: SizeLimit;
    maxHeight: SizeLimit;
    left: LengthAuto;
    right: LengthAuto;
    top: LengthAuto;
    bottom: LengthAuto;
    gridGap: Gap;
    gap: Gap;
    rowGap: Length | 'normal';
    columnGap: Length | 'normal';
    aspectRatio: number;
    flexBasis: LengthPercentage | DimensionKeyword | string | number;
    alignItems: AlignItems;
    alignSelf: AlignSelf;
    alignContent: AlignContent;
    justifyItems: JustifyItems;
    justifySelf: JustifySelf;
    justifyContent: JustifyContent;
    gridAutoRows: string;
    gridAutoColumns: string;
    gridAutoFlow: GridAutoFlow;
    gridLanesDirection: GridLanesDirection;
    fitTolerance: string;
    gridRowGap: Gap;
    gridColumnGap: Gap;
    gridArea: string;
    gridColumn: string;
    gridColumnStart: string;
    gridColumnEnd: string;
    gridRow: string;
    gridRowStart: string;
    gridRowEnd: string;
    gridTemplateRows: string;
    gridTemplateColumns: string;
    gridTemplateAreas: string;
    textOverflow: 'clip' | 'ellipsis' | string;
    textWrap: 'nowrap' | 'wrap' | 'balance';
    textTransform: 'none' | 'capitalize' | 'uppercase' | 'lowercase';
    overflow: Overflow | `${Overflow} ${Overflow}`;
    overflowX: Overflow;
    overflowY: Overflow;
    scrollBarWidth: Length;
    verticalAlign: VerticalAlign;
    cornerShape: string;
    cornerShapeTopLeft: string;
    cornerShapeTopRight: string;
    cornerShapeBottomRight: string;
    cornerShapeBottomLeft: string;
    objectPosition: string;
    borderStyle: string;
    borderLeftStyle: string;
    borderRightStyle: string;
    borderTopStyle: string;
    borderBottomStyle: string;
    borderImage: string;
    fontStretch: string;
    fontFeatureSettings: string;
    wordSpacing: string;
    hyphens: 'none' | 'manual' | 'auto';
    textIndent: string;
    lineClamp: number | 'none';
    transformOrigin: string;
    perspective: string;
    perspectiveOrigin: string;
    transformStyle: 'flat' | 'preserve-3d';
    backfaceVisibility: 'visible' | 'hidden';
    placeItems: string;
    placeContent: string;
    placeSelf: string;
    listStyle: string;
    marginInline: string;
    marginBlock: string;
    paddingInline: string;
    paddingBlock: string;
    insetInline: string;
    insetBlock: string;
    inlineSize: string;
    blockSize: string;
    writingMode: 'horizontal-tb' | 'vertical-rl' | 'vertical-lr';
    textOrientation: 'mixed' | 'upright' | 'sideways';
    textCombineUpright: 'none' | 'all' | 'digits' | `digits ${2 | 3 | 4}`;
    textSpacingTrim: 'normal' | 'space-all' | 'space-first' | 'trim-start' | 'trim-both' | 'trim-all' | 'auto';
    textCombineUpright: 'none' | 'all' | 'digits' | `digits ${2 | 3 | 4}`;
    textSpacingTrim: 'normal' | 'space-all' | 'space-first' | 'trim-start' | 'trim-both' | 'trim-all' | 'auto';
    textSpacingTrim: 'normal' | 'space-all' | 'space-first' | 'trim-start' | 'trim-both' | 'trim-all' | 'auto';
    unicodeBidi: 'normal' | 'embed' | 'bidi-override';
    backdropFilter: string;
    /** `-mason-backdrop`: who draws the blur of `backdrop-filter`. iOS only. */
    masonBackdrop: 'css' | 'system' | 'system-light' | 'system-dark';
    maskImage: string;
    maskSize: string;
    maskPosition: string;
    maskRepeat: string;
    maskOrigin: string;
    maskClip: string;
    maskMode: string;
    maskComposite: string;
    clipPath: string;
    maskBorderSource: string;
    maskBorderSlice: string;
    maskBorderWidth: string;
    maskBorderOutset: string;
    maskBorderRepeat: string;
    maskBorderMode: string;
    caretColor: string | Color;
    /** `<width> || <style> || <color>`, drawn outside the border box without taking space. */
    outline: string;
    outlineWidth: string | number;
    outlineStyle: string;
    outlineColor: string | Color;
    outlineOffset: string | number;
    /** `none`, or an axis (`x`, `y`, `both`, `block`, `inline`) and `mandatory` or `proximity`. */
    scrollSnapType: string;
    scrollSnapAlign: string;
    scrollSnapStop: 'normal' | 'always';
    scrollPadding: string | number;
    scrollPaddingTop: string | number;
    scrollPaddingRight: string | number;
    scrollPaddingBottom: string | number;
    scrollPaddingLeft: string | number;
    scrollPaddingInline: string | number;
    scrollPaddingInlineStart: string | number;
    scrollPaddingInlineEnd: string | number;
    scrollPaddingBlock: string | number;
    scrollPaddingBlockStart: string | number;
    scrollPaddingBlockEnd: string | number;
    scrollMargin: string | number;
    scrollMarginTop: string | number;
    scrollMarginRight: string | number;
    scrollMarginBottom: string | number;
    scrollMarginLeft: string | number;
    scrollMarginInline: string | number;
    scrollMarginInlineStart: string | number;
    scrollMarginInlineEnd: string | number;
    scrollMarginBlock: string | number;
    scrollMarginBlockStart: string | number;
    scrollMarginBlockEnd: string | number;
    /** `collapse` shares the borders between a table's cells, which then have no spacing. */
    borderCollapse: 'separate' | 'collapse';
    /** The space between a table's columns, and its rows when there are two values. */
    borderSpacing: string | number;
    /** Set on the table or its caption. */
    captionSide: 'top' | 'bottom';
    /** `fixed` sizes a table's columns from its first row and columns, without looking at the content. */
    tableLayout: 'auto' | 'fixed';
    /** `<property> <duration> <timing function> <delay>`, comma separated. */
    transition: string;
    transitionProperty: string;
    transitionDuration: string;
    transitionTimingFunction: string;
    transitionDelay: string;
  }
}

interface Style {
  boxSizing: BoxSizing;
  display: Display;
  position: Position;
  flexDirection: FlexDirection;
  flexWrap: FlexWrap;
  flex: string | 'auto' | 'none' | number | 'initial';
  flexFlow: string;
  minWidth: SizeLimit;
  minHeight: SizeLimit;
  width: DimensionLength;
  height: DimensionLength;
  maxWidth: SizeLimit;
  maxHeight: SizeLimit;
  left: LengthAuto;
  right: LengthAuto;
  top: LengthAuto;
  bottom: LengthAuto;
  margin: LengthAuto;
  marginLeft: LengthAuto;
  marginRight: LengthAuto;
  marginTop: LengthAuto;
  marginBottom: LengthAuto;
  padding: Length;
  paddingLeft: Length;
  paddingRight: Length;
  paddingTop: Length;
  paddingBottom: Length;
  listStyleType: ListStyleType;
  gridGap: Gap;
  gap: Gap;
  rowGap: Length | 'normal';
  columnGap: Length | 'normal';
  aspectRatio: number;
  flexBasis: LengthPercentage | DimensionKeyword | string | number;
  alignItems: AlignItems;
  alignSelf: AlignSelf;
  alignContent: AlignContent;
  justifyItems: JustifyItems;
  justifySelf: JustifySelf;
  justifyContent: JustifyContent;
  gridAutoRows: string;
  gridAutoColumns: string;
  gridAutoFlow: GridAutoFlow;
  gridLanesDirection: GridLanesDirection;
  fitTolerance: string;
  gridRowGap: Gap;
  gridColumnGap: Gap;
  gridArea: string;
  gridColumn: string;
  gridColumnStart: string;
  gridColumnEnd: string;
  gridRow: string;
  gridRowStart: string;
  gridRowEnd: string;
  gridTemplateRows: string;
  gridTemplateColumns: string;
  gridTemplateAreas: string;
  textOverflow: 'clip' | 'ellipsis' | string;
  textWrap: 'nowrap' | 'wrap' | 'balance';
  textTransform: 'none' | 'capitalize' | 'uppercase' | 'lowercase';
  overflow: Overflow | `${Overflow} ${Overflow}`;
  overflowX: Overflow;
  overflowY: Overflow;
  scrollBarWidth: Length;
  verticalAlign: VerticalAlign;
  cornerShape: string;
  cornerShapeTopLeft: string;
  cornerShapeTopRight: string;
  cornerShapeBottomRight: string;
  cornerShapeBottomLeft: string;
  objectPosition: string;
  borderStyle: string;
  borderLeftStyle: string;
  borderRightStyle: string;
  borderTopStyle: string;
  borderBottomStyle: string;
  borderImage: string;
  fontStretch: string;
  fontFeatureSettings: string;
  wordSpacing: string;
  hyphens: 'none' | 'manual' | 'auto';
  textIndent: string;
  lineClamp: number | 'none';
  transformOrigin: string;
  perspective: string;
  perspectiveOrigin: string;
  transformStyle: 'flat' | 'preserve-3d';
  backfaceVisibility: 'visible' | 'hidden';
  placeItems: string;
  placeContent: string;
  placeSelf: string;
  listStyle: string;
  marginInline: string;
  marginBlock: string;
  paddingInline: string;
  paddingBlock: string;
  insetInline: string;
  insetBlock: string;
  inlineSize: string;
  blockSize: string;
  writingMode: 'horizontal-tb' | 'vertical-rl' | 'vertical-lr';
  textOrientation: 'mixed' | 'upright' | 'sideways';
  textCombineUpright: 'none' | 'all' | 'digits' | `digits ${2 | 3 | 4}`;
  textSpacingTrim: 'normal' | 'space-all' | 'space-first' | 'trim-start' | 'trim-both' | 'trim-all' | 'auto';
  unicodeBidi: 'normal' | 'embed' | 'bidi-override';
  backdropFilter: string;
  /** `-mason-backdrop`: who draws the blur of `backdrop-filter`. iOS only. */
  masonBackdrop: 'css' | 'system' | 'system-light' | 'system-dark';
  maskImage: string;
  maskSize: string;
  maskPosition: string;
  maskRepeat: string;
  maskOrigin: string;
  maskClip: string;
  maskMode: string;
  maskComposite: string;
  clipPath: string;
  maskBorderSource: string;
  maskBorderSlice: string;
  maskBorderWidth: string;
  maskBorderOutset: string;
  maskBorderRepeat: string;
  maskBorderMode: string;
  caretColor: string | Color;
  /** `<width> || <style> || <color>`, drawn outside the border box without taking space. */
  outline: string;
  outlineWidth: string | number;
  outlineStyle: string;
  outlineColor: string | Color;
  outlineOffset: string | number;
  /** `none`, or an axis (`x`, `y`, `both`, `block`, `inline`) and `mandatory` or `proximity`. */
  scrollSnapType: string;
  scrollSnapAlign: string;
  scrollSnapStop: 'normal' | 'always';
  scrollPadding: string | number;
  scrollPaddingTop: string | number;
  scrollPaddingRight: string | number;
  scrollPaddingBottom: string | number;
  scrollPaddingLeft: string | number;
  scrollPaddingInline: string | number;
  scrollPaddingInlineStart: string | number;
  scrollPaddingInlineEnd: string | number;
  scrollPaddingBlock: string | number;
  scrollPaddingBlockStart: string | number;
  scrollPaddingBlockEnd: string | number;
  scrollMargin: string | number;
  scrollMarginTop: string | number;
  scrollMarginRight: string | number;
  scrollMarginBottom: string | number;
  scrollMarginLeft: string | number;
  scrollMarginInline: string | number;
  scrollMarginInlineStart: string | number;
  scrollMarginInlineEnd: string | number;
  scrollMarginBlock: string | number;
  scrollMarginBlockStart: string | number;
  scrollMarginBlockEnd: string | number;
  /** `collapse` shares the borders between a table's cells, which then have no spacing. */
  borderCollapse: 'separate' | 'collapse';
  /** The space between a table's columns, and its rows when there are two values. */
  borderSpacing: string | number;
  /** Set on the table or its caption. */
  captionSide: 'top' | 'bottom';
  /** `fixed` sizes a table's columns from its first row and columns, without looking at the content. */
  tableLayout: 'auto' | 'fixed';
  /** `<property> <duration> <timing function> <delay>`, comma separated. */
  transition: string;
  transitionProperty: string;
  transitionDuration: string;
  transitionTimingFunction: string;
  transitionDelay: string;
}

interface IViewBase {
  style: Style;
  boxSizing: BoxSizing;
  display: Display;
  position: Position;
  flexDirection: FlexDirection;
  flexWrap: FlexWrap;
  flex: string | 'auto' | 'none' | number | 'initial';
  flexFlow: string;
  width: DimensionLength;
  height: DimensionLength;
  maxWidth: SizeLimit;
  maxHeight: SizeLimit;
  left: Length;
  right: Length;
  top: Length;
  bottom: Length;
  gridGap: Gap;
  gap: Gap;
  rowGap: Length | 'normal';
  columnGap: Length | 'normal';
  aspectRatio: number;
  flexBasis: DimensionLength;
  alignItems: AlignItems;
  alignSelf: AlignSelf;
  alignContent: AlignContent;
  justifyItems: JustifyItems;
  justifySelf: JustifySelf;
  justifyContent: JustifyContent;
  gridAutoRows: string;
  gridAutoColumns: string;
  gridAutoFlow: GridAutoFlow;
  gridLanesDirection: GridLanesDirection;
  fitTolerance: string;
  gridRowGap: Gap;
  gridColumnGap: Gap;
  gridArea: string;
  gridColumn: string;
  gridColumnStart: string;
  gridColumnEnd: string;
  gridRow: string;
  gridRowStart: string;
  gridRowEnd: string;
  gridTemplateRows: string;
  gridTemplateColumns: string;
  gridTemplateAreas: string;
  textOverflow: 'clip' | 'ellipsis' | string;
  textWrap: 'nowrap' | 'wrap' | 'balance';
  textTransform: 'none' | 'capitalize' | 'uppercase' | 'lowercase';
  overflow: Overflow;
  overflowX: Overflow;
  overflowY: Overflow;
  scrollBarWidth: number | CoreTypes.LengthType;
  verticalAlign: VerticalAlign;
  cornerShape: string;
  cornerShapeTopLeft: string;
  cornerShapeTopRight: string;
  cornerShapeBottomRight: string;
  cornerShapeBottomLeft: string;
  objectPosition: string;
  borderStyle: string;
  borderLeftStyle: string;
  borderRightStyle: string;
  borderTopStyle: string;
  borderBottomStyle: string;
  borderImage: string;
  fontStretch: string;
  fontFeatureSettings: string;
  wordSpacing: string;
  hyphens: 'none' | 'manual' | 'auto';
  textIndent: string;
  lineClamp: number | 'none';
  transformOrigin: string;
  perspective: string;
  perspectiveOrigin: string;
  transformStyle: 'flat' | 'preserve-3d';
  backfaceVisibility: 'visible' | 'hidden';
  placeItems: string;
  placeContent: string;
  placeSelf: string;
  listStyle: string;
  marginInline: string;
  marginBlock: string;
  paddingInline: string;
  paddingBlock: string;
  insetInline: string;
  insetBlock: string;
  inlineSize: string;
  blockSize: string;
  writingMode: 'horizontal-tb' | 'vertical-rl' | 'vertical-lr';
  textOrientation: 'mixed' | 'upright' | 'sideways';
  textCombineUpright: 'none' | 'all' | 'digits' | `digits ${2 | 3 | 4}`;
  textSpacingTrim: 'normal' | 'space-all' | 'space-first' | 'trim-start' | 'trim-both' | 'trim-all' | 'auto';
  unicodeBidi: 'normal' | 'embed' | 'bidi-override';
  backdropFilter: string;
  /** `-mason-backdrop`: who draws the blur of `backdrop-filter`. iOS only. */
  masonBackdrop: 'css' | 'system' | 'system-light' | 'system-dark';
  maskImage: string;
  maskSize: string;
  maskPosition: string;
  maskRepeat: string;
  maskOrigin: string;
  maskClip: string;
  maskMode: string;
  maskComposite: string;
  clipPath: string;
  maskBorderSource: string;
  maskBorderSlice: string;
  maskBorderWidth: string;
  maskBorderOutset: string;
  maskBorderRepeat: string;
  maskBorderMode: string;
  caretColor: string | Color;
  /** `<width> || <style> || <color>`, drawn outside the border box without taking space. */
  outline: string;
  outlineWidth: string | number;
  outlineStyle: string;
  outlineColor: string | Color;
  outlineOffset: string | number;
  /** `none`, or an axis (`x`, `y`, `both`, `block`, `inline`) and `mandatory` or `proximity`. */
  scrollSnapType: string;
  scrollSnapAlign: string;
  scrollSnapStop: 'normal' | 'always';
  scrollPadding: string | number;
  scrollPaddingTop: string | number;
  scrollPaddingRight: string | number;
  scrollPaddingBottom: string | number;
  scrollPaddingLeft: string | number;
  scrollPaddingInline: string | number;
  scrollPaddingInlineStart: string | number;
  scrollPaddingInlineEnd: string | number;
  scrollPaddingBlock: string | number;
  scrollPaddingBlockStart: string | number;
  scrollPaddingBlockEnd: string | number;
  scrollMargin: string | number;
  scrollMarginTop: string | number;
  scrollMarginRight: string | number;
  scrollMarginBottom: string | number;
  scrollMarginLeft: string | number;
  scrollMarginInline: string | number;
  scrollMarginInlineStart: string | number;
  scrollMarginInlineEnd: string | number;
  scrollMarginBlock: string | number;
  scrollMarginBlockStart: string | number;
  scrollMarginBlockEnd: string | number;
  /** `collapse` shares the borders between a table's cells, which then have no spacing. */
  borderCollapse: 'separate' | 'collapse';
  /** The space between a table's columns, and its rows when there are two values. */
  borderSpacing: string | number;
  /** Set on the table or its caption. */
  captionSide: 'top' | 'bottom';
  /** `fixed` sizes a table's columns from its first row and columns, without looking at the content. */
  tableLayout: 'auto' | 'fixed';
  /** `<property> <duration> <timing function> <delay>`, comma separated. */
  transition: string;
  transitionProperty: string;
  transitionDuration: string;
  transitionTimingFunction: string;
  transitionDelay: string;
  /** `none` leaves the element itself out of hit testing; children set back to `auto` still take touches. Inherited. */
  pointerEvents: 'auto' | 'none';
  /** Whether the user can select the text inside. `auto` takes the parent's value, and is `none` when no ancestor sets one. */
  userSelect: 'auto' | 'none' | 'text' | 'all' | 'contain';
  /** `isolate` keeps the `z-index` of everything inside within this element. */
  isolation: 'auto' | 'isolate';

  /** How the element mixes with what its stacking context has painted below it. */
  mixBlendMode: MixBlendMode;
  /** Whether `@container` rules inside can ask for its size: `inline-size` for its width, `size` for both. */
  containerType: 'normal' | 'inline-size' | 'size';
  /** The names `@container` rules find it by, separated by spaces. */
  containerName: string;
  /** `name / type`. */
  container: string;
  /** The mouse cursor over the element on Windows, Linux and Mac Catalyst. Inherited. */
  cursor: string;
  elementFromPoint(x: number, y: number): ViewBase | null;
}

class VBase extends ViewBase implements IViewBase {
  style: Style;

  /**
   * Enable or disable CSS defaults
   * for the entire Mason tree.
   *
   * When `true` every element starts from a clean, browser-normalised slate:
   *  - `box-sizing: border-box`
   *  - `margin: 0`, `padding: 0`, `border-width: 0`
   *  - `background: transparent`
   *  - `list-style: none` on lists
   *  - `display: block` on `<img>`
   *
   * This is a **tree-global** flag; set it **before** creating views for the
   * cleanest result.
   *
   * @example
   * ```ts
   * import { View } from '@triniwiz/nativescript-masonkit';
   * View.preflight = true; // enable at app startup
   * ```
   */
  static preflight: boolean;

  /**
   * Returns the top-most Mason/NativeScript element at a point in this view's
   * visible local coordinate space. `x` and `y` are CSS pixels (dips) on every
   * platform, the unit touch events report.
   */
  elementFromPoint(x: number, y: number): ViewBase | null;

  /**
   * Scroll offsets and sizes, in CSS pixels. `scroll` and `scrollend` events don't bubble and are
   * only raised for an element with a listener.
   */
  scrollTop: number;
  scrollLeft: number;
  /** Size reads run a pending layout first, as on the web. */
  readonly scrollWidth: number;
  readonly scrollHeight: number;
  readonly clientWidth: number;
  readonly clientHeight: number;
  /** Left and top border widths. */
  readonly clientLeft: number;
  readonly clientTop: number;
  /** The border box before transforms, in whole pixels. */
  readonly offsetWidth: number;
  readonly offsetHeight: number;
  /** From the padding edge of `offsetParent`, whatever is scrolled. */
  readonly offsetLeft: number;
  readonly offsetTop: number;
  /** The nearest positioned ancestor, else the outermost Mason element; null for a root, a fixed or an undisplayed element. */
  readonly offsetParent: ViewBase | null;
  /** The smallest box around the element in its window, transforms and scrolling included: the coordinates of `clientX` and `clientY`. */
  getBoundingClientRect(): DOMRect;
  /** One box, or one for each line of an inline element; none while the element isn't shown. */
  getClientRects(): DOMRect[];
  scrollTo(options?: ScrollToOptions): void;
  scrollTo(x: number, y: number): void;
  scroll(options?: ScrollToOptions): void;
  scroll(x: number, y: number): void;
  scrollBy(options?: ScrollToOptions): void;
  scrollBy(x: number, y: number): void;
  scrollIntoView(arg?: boolean | ScrollIntoViewOptions): void;

  /**
   * Pointer events for `pointerId` go to this element until it's released or the pointer goes up.
   * Touch and pen pointers are captured to their `pointerdown` target already. Throws a
   * `NotFoundError` for a pointer that isn't down (or, for a mouse, has no button pressed).
   */
  setPointerCapture(pointerId: number): void;
  releasePointerCapture(pointerId: number): void;
  hasPointerCapture(pointerId: number): boolean;

  /**
   * Desktop: 0 or more makes the element a Tab stop, in document order; a negative value leaves it
   * to clicks and `focus()`. Buttons, inputs, `<summary>` and links with an `href` are stops already.
   */
  tabIndex: number;
  /** The tooltip shown on hover on Windows, Linux and Mac Catalyst. Screen readers read it as the element's description. */
  title: string;
  /** `tabIndex` under its HTML name. */
  tabindex: number;

  /** Clicks the element from code: its `click` listeners run, then what a click on it does. */
  click(): void;

  focus(): boolean;
  blur(): void;
}

/** DOM KeyboardEvent, raised for `keydown` and `keyup` at the focused element. */
export interface KeyboardEvent {
  readonly type: string;
  readonly target: ViewBase | null;
  readonly currentTarget: ViewBase | null;
  /** The character typed or the key's name, such as `a`, `Enter` or `ArrowLeft`. */
  readonly key: string;
  /** The physical key, whatever the layout, such as `KeyA` or `Space`. */
  readonly code: string;
  readonly repeat: boolean;
  readonly ctrlKey: boolean;
  readonly shiftKey: boolean;
  readonly altKey: boolean;
  readonly metaKey: boolean;
  preventDefault(): void;
  stopPropagation(): void;
  stopImmediatePropagation(): void;
}

/** DOM FocusEvent, raised for `focus`, `blur`, `focusin` and `focusout`. */
export interface FocusEvent {
  readonly type: string;
  readonly target: ViewBase | null;
  readonly currentTarget: ViewBase | null;
  /** The element the focus came from or goes to. */
  readonly relatedTarget: ViewBase | null;
  stopPropagation(): void;
  stopImmediatePropagation(): void;
}

/** Raised for `transitionrun`, `transitionstart`, `transitionend` and `transitioncancel`. */
export interface TransitionEvent {
  readonly eventName: string;
  /** The element whose property changes. */
  readonly target: ViewBase;
  /** The element the listener is on. */
  readonly object: ViewBase;
  /** The CSS name, such as `background-color`. */
  readonly propertyName: string;
  /** Seconds the transition had run for, without its delay. */
  readonly elapsedTime: number;
}

/**
 * DOM PointerEvent, raised for `pointerdown`, `pointermove`, `pointerup`, `pointercancel`,
 * `pointerover`, `pointerout`, `pointerenter`, `pointerleave`, `gotpointercapture` and
 * `lostpointercapture`. Coordinates are CSS pixels; `clientX/Y` are relative to the window and
 * `offsetX/Y` to the target element.
 */
export interface PointerEvent {
  readonly type: string;
  readonly target: ViewBase | null;
  readonly currentTarget: ViewBase | null;
  readonly relatedTarget: ViewBase | null;
  readonly bubbles: boolean;
  readonly cancelable: boolean;
  readonly defaultPrevented: boolean;
  readonly timeStamp: number;
  readonly pointerId: number;
  readonly pointerType: 'mouse' | 'pen' | 'touch' | '';
  readonly isPrimary: boolean;
  readonly clientX: number;
  readonly clientY: number;
  readonly screenX: number;
  readonly screenY: number;
  readonly pageX: number;
  readonly pageY: number;
  readonly x: number;
  readonly y: number;
  readonly offsetX: number;
  readonly offsetY: number;
  readonly movementX: number;
  readonly movementY: number;
  readonly button: number;
  readonly buttons: number;
  readonly width: number;
  readonly height: number;
  readonly pressure: number;
  readonly tangentialPressure: number;
  readonly tiltX: number;
  readonly tiltY: number;
  readonly twist: number;
  readonly ctrlKey: boolean;
  readonly shiftKey: boolean;
  readonly altKey: boolean;
  readonly metaKey: boolean;
  getCoalescedEvents(): PointerEvent[];
  getPredictedEvents(): PointerEvent[];
  preventDefault(): void;
  stopPropagation(): void;
  stopImmediatePropagation(): void;
}

export type ScrollBehavior = 'auto' | 'instant' | 'smooth';
export type ScrollLogicalPosition = 'start' | 'center' | 'end' | 'nearest';

export interface ScrollToOptions {
  left?: number;
  top?: number;
  behavior?: ScrollBehavior;
}

export interface ScrollIntoViewOptions {
  block?: ScrollLogicalPosition;
  inline?: ScrollLogicalPosition;
  behavior?: ScrollBehavior;
}

export class View extends VBase {}

export class TextBase extends VBase {
  textContent: string;
}

export class Text extends TextBase {}

export class Img extends VBase {
  src: string;
  /** What the image shows, for screen readers; empty for one that is only decoration. */
  alt: string;
}

export class Scroll extends VBase {}

/** What `<input>`, `<textarea>`, `<select>` and `<button>` share. */
interface FormControl {
  name: string;
  disabled: boolean;
  /** The form the control is in; set it to a form's `id` to join that one. */
  get form(): any;
  set form(id: string);
  /** Whether validation looks at the control: not while it's disabled or read-only. */
  readonly willValidate: boolean;
  readonly validity: ValidityState;
  /** What's wrong with the value, empty while it's valid. */
  readonly validationMessage: string;
  /** Makes the control invalid with this message; an empty one clears it. */
  setCustomValidity(message: string): void;
  /** Whether the value is valid; raises `invalid` when it isn't. */
  checkValidity(): boolean;
  /** `checkValidity()`, focusing the control when it fails. */
  reportValidity(): boolean;
}

export interface Button extends FormControl {}
export class Button extends TextBase {
  /** What a click does to the button's form. */
  type: 'submit' | 'reset' | 'button';
  /** Sent with the form when this button submits it. */
  value: string;
}

export class Br extends TextBase {}

export interface InputBase extends FormControl {}
export class InputBase extends VBase {
  value: string;
  /** The initial value, which a form reset puts back. */
  defaultValue: string;
  placeholder: string;
  readOnly: boolean;
  required: boolean;
  /** Takes the focus when it's first shown. */
  autofocus: boolean;
  /** -1 for no limit. */
  minLength: number;
  /** The most a user can enter, in UTF-16 units; -1 for no limit. */
  maxLength: number;
  /** In UTF-16 units; `null` for input types without a selection, such as `email` and `number`. */
  selectionStart: number | null;
  selectionEnd: number | null;
  selectionDirection: 'forward' | 'backward' | 'none' | null;
  setSelectionRange(start: number | null, end: number | null, direction?: 'forward' | 'backward' | 'none'): void;
  /** Selects all the text. */
  select(): void;
  /** Replaces a part of the text, the selected one by default. */
  setRangeText(replacement: string, start?: number, end?: number, mode?: 'select' | 'start' | 'end' | 'preserve'): void;
}

export class Input extends InputBase {
  type: InputType;
  checked: boolean;
  /** The initial checked state, which a form reset puts back. */
  defaultChecked: boolean;
  min: string;
  max: string;
  step: string;
  /** A regular expression the whole value must match. */
  pattern: string;
  size: number;
  accept: string;
  multiple: boolean;
  valueAsNumber: number;
  valueAsDate: Date | null;
  /** Opens the picker of a `file`, `color` or `date` input or the menu of a select. */
  showPicker(): void;
}

export class TextNode {
  data: string;

  readonly length: number;

  appendData(s: string): this;

  deleteData(offset: number, count: number): this;

  insertData(s: string, offset: number): this;

  substringData(offset: number, count: number): string;
}

declare class MasonList extends VBase {
  static itemLoadingEvent: string;
  static itemTapEvent: string;
  static loadMoreItemsEvent: string;
  static itemDisposedEvent: string;
  items: any[] | ItemsSource;
  itemTemplate: string | Template;
  itemTemplates: string | Array<KeyedTemplate>;
  itemTemplateSelector: string | ((item: any, index: number, items: any) => string);
  itemIdGenerator: (item: any, index: number, items: any) => number;
  refresh(): void;
  scrollToIndex(index: number): void;
  scrollToIndexAnimated(index: number): void;
}

/** The data-bound list. `Ul`, `Ol` and `Li` are the HTML elements from `./web`. */
export class UnorderedList extends MasonList {}

export class OrderedList extends MasonList {}

export class TextAreaBase extends InputBase {}

export class TextArea extends TextAreaBase {
  rows: number;
  cols: number;
}

export * from './web';
export { DOMRect } from './dom-rect';
export * from './selection';
export * from './resize-observer';
export * from './computed-style';
export * from './intersection-observer';
export { registerAppFontsDirectory } from './fonts';
export type { ValidityState } from './form-validity';

export { setCssDiagnostics, getCssDiagnostics, clearCssDiagnostics, formatCssDiagnostics, cssDiagnosticsEnabled } from './diagnostics';
export type { CssDiagnostic, CssDiagnosticKind, CssDiagnosticsOptions } from './diagnostics';

export { setCssUnitContext, cssUnits } from './units';
export { setAppFolder } from './app-folder';
export type { CssUnitContext } from './units';

export { frameworkRegistry, readChildNodes, readLinkedList, type MasonFrameworkAdapter, type MasonNodeKind } from './framework-registry';
export { hasTextRun } from './text-runs';
export type BoxShadowRenderMode = 'auto' | 'render-node' | 'software';

/**
 * Global override for the Android box shadow backend.
 * 'auto' (default) renders with RenderNode on API 31+ hardware canvases and
 * with bitmaps otherwise; the override applies process-wide, including to
 * already-attached views.
 */
export declare function setBoxShadowRenderMode(mode: BoxShadowRenderMode): void;

/**
 * Global override for the software shadow raster scale (a linear scale in
 * (0, 1]); pass null to restore the dynamic downsampling policy. Mostly
 * useful when visually comparing the two backends at equal fidelity.
 */
export declare function setBoxShadowSoftwareRasterScale(scale: number | null): void;
