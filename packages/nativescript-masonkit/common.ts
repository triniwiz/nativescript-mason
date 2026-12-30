/* eslint-disable @typescript-eslint/no-explicit-any */
/* eslint-disable @typescript-eslint/ban-ts-comment */
import { cssUnits } from './units';
import {
  AddChildFromBuilder,
  CustomLayoutView,
  ProxyViewContainer,
  Utils,
  View as NSView,
  ViewBase as NSViewBase,
  getViewById,
  Property,
  CoercibleProperty,
  widthProperty,
  heightProperty,
  View,
  CoreTypes,
  Length as CoreLength,
  PercentLength as CorePercentLength,
  marginLeftProperty,
  marginRightProperty,
  marginTopProperty,
  marginBottomProperty,
  minWidthProperty,
  minHeightProperty,
  fontSizeProperty,
  fontWeightProperty,
  fontStyleProperty,
  colorProperty,
  Color,
  lineHeightProperty,
  letterSpacingProperty,
  textAlignmentProperty,
  textDecorationProperty,
  borderLeftWidthProperty,
  borderTopWidthProperty,
  borderRightWidthProperty,
  borderBottomWidthProperty,
  backgroundColorProperty,
  paddingLeftProperty,
  paddingRightProperty,
  paddingTopProperty,
  paddingBottomProperty,
  zIndexProperty,
  directionProperty,
  PseudoClassHandler,
} from '@nativescript/core';
import { Display, Gap, GridAutoFlow, GridLanesDirection, JustifyItems, JustifySelf, Length, LengthAuto, Overflow, Position, BoxSizing, VerticalAlign, FlexDirection, Float, Clear, ListStyleType } from '.';
import { alignItemsProperty, alignSelfProperty, flexDirectionProperty, flexGrowProperty, flexShrinkProperty, flexWrapProperty, justifyContentProperty } from '@nativescript/core/ui/layouts/flexbox-layout';
// The per-corner radius and per-side colour longhands core's `border-radius`
// / `border-color` shorthands expand into. They live in the styling module
// rather than core's root export, unlike the border *width* longhands above.
import { fontInternalProperty, fontScaleInternalProperty, backgroundInternalProperty, borderTopLeftRadiusProperty, borderTopRightRadiusProperty, borderBottomRightRadiusProperty, borderBottomLeftRadiusProperty, borderTopColorProperty, borderRightColorProperty, borderBottomColorProperty, borderLeftColorProperty, visibilityProperty, translateXProperty, translateYProperty, scaleXProperty, scaleYProperty, rotateProperty, rotateXProperty, rotateYProperty, perspectiveProperty as corePerspectiveProperty } from '@nativescript/core/ui/styling/style-properties';
import { iosAccessibilityAdjustsFontSizeProperty, iosAccessibilityMaxFontScaleProperty, iosAccessibilityMinFontScaleProperty } from '@nativescript/core/accessibility/accessibility-properties';
import { _forceStyleUpdate } from './utils';
import { _getStyleProperties } from '@nativescript/core/ui/core/properties';
import { restoreDefaultsIn } from './element-defaults';
import { borderRadiusCorners, composeBorderRadius, isCssLength, parseCornerRadius, toCamelCase } from './css-shorthands';
import type { CornerIndex, CornerRadius } from './css-shorthands';
import { installLogicalBoxes } from './logical-boxes';
import type { EventData, TouchGestureEventData } from '@nativescript/core';
import { originXProperty, originYProperty } from '@nativescript/core/ui/core/view';
import { animateTransforms } from './css-keyframes';
import { declaresTransition, flushTransitions, transitionsLoaded, transitionsUnloaded } from './css-transitions';
import { controlLoaded, controlUnloaded, defineAttribute, defineControl, fireEvent, flag, formPart_, isControl, wireControl } from './forms';
import { adoptForeignLayout, invalidateOnLayoutRequest, releaseForeignLayout, withRootSafeArea } from './foreign-layout';
import { cssDiagnosticsEnabled, reportUnknownProperties } from './diagnostics';
import { Style as MasonStyle, Style, nodeHelper, cssLengthToDip, flushStyleSyncs, queueContentFlush, resolveCssMathIn } from './style';
import {
  alignContentProperty,
  aspectRatioProperty,
  backgroundProperty,
  borderRadiusProperty,
  bottomProperty,
  boxSizingProperty,
  clearProperty,
  columnGapProperty,
  cornerShapeProperty,
  displayProperty,
  applyDisplay,
  filterProperty,
  flexBasisProperty,
  floatProperty,
  gridAreaProperty,
  gridAutoColumnsProperty,
  gridAutoFlowProperty,
  gridLanesDirectionProperty,
  fitToleranceProperty,
  orderProperty,
  writtenLonghands,
  gridAutoRowsProperty,
  gridColumnEndProperty,
  gridColumnProperty,
  gridColumnStartProperty,
  gridRowEndProperty,
  gridRowProperty,
  gridRowStartProperty,
  gridTemplateAreasProperty,
  gridTemplateColumnsProperty,
  gridTemplateRowsProperty,
  justifyItemsProperty,
  justifySelfProperty,
  leftProperty,
  marginProperty,
  maxHeightProperty,
  maxWidthProperty,
  overflowXProperty,
  overflowYProperty,
  paddingProperty,
  positionProperty,
  rightProperty,
  rowGapProperty,
  scrollBarWidthProperty,
  textOverFlowProperty,
  textProperty,
  textWrapProperty,
  topProperty,
  verticalAlignProperty,
  boxShadowProperty,
  transformProperty,
  borderColorProperty,
  borderTopStyleProperty,
  borderRightStyleProperty,
  borderBottomStyleProperty,
  borderLeftStyleProperty,
  backgroundImageProperty,
  listStyleTypeProperty,
  listStylePositionProperty,
  installMasonSizeUnits,
  masonRawDeclaration,
  logicalLonghands,
} from './properties';
import { masonLayout } from './display-density';
import type { DOMRect } from './dom-rect';
import { boundingRect, clientRects, offsetBox, offsetParentOf } from './geometry';
import { isMasonView_, isTextChild_, isText_, uaFontScale_, isPlaceholder_, text_, generated_, native_, textNode_, textNodeIndex_, textNodeProxied_, pseudoStyles_, emptyTextNode_, borderRadiusCorners_, eventType_, remapLogicalBoxes_, touchAction_, pointerEvents_, userSelect_, inlineNative_, uaText_, ownTextColor_, nativeListeners_, tabIndex_, aria_, cursor_, title_ } from './symbols';
import { Tree } from './tree';
import { masonDelegate, masonEngine } from './panel-helpers';
import { TextNode } from './text-node';
import { compile } from './pseudo';
import { applyAllAria, applyAria, defineAria, type AriaAttributes } from './aria';
import { frameworkRegistry } from './framework-registry';
import { reconcileTextRuns } from './text-runs';
import './generated-content';
import './container-queries';
import type { TextRunReconcileOptions } from './text-runs';

const TRIM_BOTH: TextRunReconcileOptions = Object.freeze({ trimLeading: true, trimTrailing: true });
const TRIM_NONE: TextRunReconcileOptions = Object.freeze({ trimLeading: false, trimTrailing: false });
const BLOCK_TEXT_TAGS = new Set(['p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'blockquote', 'li', 'pre']);
const BLOCKIFYING_DISPLAYS = new Set(['flex', 'inline-flex', 'grid', 'inline-grid', 'grid-lanes', 'inline-grid-lanes']);

declare const kotlin: any;

export function hasPseudoClasses(child: any): boolean {
  return child?.cssPseudoClasses instanceof Set;
}

export function setPseudoClass(view: any, name: string, on: boolean) {
  if (on) view.addSinglePseudoClass(name);
  else view.deleteSinglePseudoClass(name);
}

function getViewStyle(view: WeakRef<NSViewBase> | WeakRef<TextBase>): MasonStyle {
  const ret: NSViewBase & { _styleHelper: MasonStyle } = (__ANDROID__ ? view.get() : view.deref()) as never;
  return ret._styleHelper as MasonStyle;
}

export interface MasonChild extends ViewBase {}

function getWeakRefValue<T extends object>(value: WeakRef<T> | T | null | undefined): T | null {
  if (!value) return null;
  const maybeWeakRef = value as any;
  if (typeof maybeWeakRef.get === 'function') return maybeWeakRef.get();
  if (typeof maybeWeakRef.deref === 'function') return maybeWeakRef.deref();
  return value as T;
}

function nativeOwnerFor(nativeView: any): ViewBase | NSViewBase | null {
  if (!nativeView) return null;
  const owner = getWeakRefValue<ViewBase | NSViewBase>(nativeView.__masonOwner);
  if (owner) return owner;
  return frameworkRegistry.getElement(nativeView);
}

function nativeViewFor(owner: any): any {
  return owner?.nativeViewProtected ?? owner?.[native_];
}

interface NativeListener {
  arg: string;
  callback: any;
  thisArg: any;
  id: any;
  listener?: any;
  tapped?: any;
}

/** The engine node of a native element. Android text, image and input views have it as a getter only. */
function nativeNodeOf(view: any, native: any): any {
  if (__ANDROID__) return native.getNode?.() ?? native.node;
  return native.node ?? (__IOS__ ? view.ios?.node : undefined);
}

// The native value for an element without a `tabindex`.
const NO_TAB_INDEX = -0x80000000;

const POINTER_EVENTS = new Set(['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'pointerover', 'pointerout', 'pointerenter', 'pointerleave', 'gotpointercapture', 'lostpointercapture']);

// Events whose names have more than one word.
const COMPOUND_EVENTS = new Set([...POINTER_EVENTS, 'keydown', 'keyup', 'focusin', 'focusout', 'beforeinput', 'compositionstart', 'compositionupdate', 'compositionend', 'scrollend', 'selectstart', 'selectionchange', 'transitionrun', 'transitionstart', 'transitionend', 'transitioncancel']);

/** The DOM's name for an event, for renderers that pass `onKeyDown` on as `keyDown`. */
function domEventName(eventName: any): any {
  if (typeof eventName !== 'string') return eventName;
  const lower = eventName.toLowerCase();
  return COMPOUND_EVENTS.has(lower) ? lower : eventName;
}

const LISTENER_FLAGS = ['once', 'capture', 'passive'];

/** The web's listener options, which arrive as `thisArg`. An Observable used as one has a `once` method, not a flag. */
function isListenerOptions(value: unknown): value is { once?: boolean; capture?: boolean; passive?: boolean; signal?: unknown } {
  if (!value || typeof value !== 'object') return false;
  if (LISTENER_FLAGS.some((flag) => typeof value[flag] === 'boolean')) return true;
  const keys = Object.keys(value);
  return keys.length > 0 && keys.every((key) => key === 'signal' || LISTENER_FLAGS.includes(key));
}

function masonNativeEventName(eventName: string): string | null {
  if (POINTER_EVENTS.has(eventName)) return eventName;
  switch (eventName) {
    case 'tap':
    case 'click':
      return 'click';
    case 'beforeinput':
    case 'input':
    case 'change':
    case 'cancel':
    case 'compositionstart':
    case 'compositionupdate':
    case 'compositionend':
    case 'focus':
    case 'blur':
    case 'focusin':
    case 'focusout':
    case 'keydown':
    case 'keyup':
    case 'scroll':
    case 'scrollend':
    case 'selectstart':
    case 'selectionchange':
      return eventName;
    default:
      return null;
  }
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

type ScrollMetric = 'scrollWidth' | 'scrollHeight' | 'clientWidth' | 'clientHeight';

const SCROLL_POSITIONS: Record<ScrollLogicalPosition, number> = { start: 0, center: 1, end: 2, nearest: 3 };

// Scroll offsets and sizes are read from the native view on demand, after a pending layout, in CSS pixels.
function nativeScrollOffset(view: any, vertical: boolean): number {
  const native = view[native_];
  if (!native) return 0;
  flushStyleSyncs();
  if (__ANDROID__) {
    const scroll = org.nativescript.mason.masonkit.WebScroll;
    return masonLayout.toDeviceIndependentPixels(vertical ? scroll.scrollTop(native) : scroll.scrollLeft(native));
  }
  if (__APPLE__) {
    return (vertical ? native.mason_scrollTop : native.mason_scrollLeft) ?? 0;
  }
  if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
    return (vertical ? masonEngine().ScrollTop(native) : masonEngine().ScrollLeft(native)) ?? 0;
  }
  return 0;
}

function nativeScrollMetric(view: any, metric: ScrollMetric): number {
  const native = view[native_];
  if (!native) return 0;
  flushStyleSyncs();
  let value = 0;
  if (__ANDROID__) {
    value = masonLayout.toDeviceIndependentPixels(org.nativescript.mason.masonkit.WebScroll[metric](native));
  } else if (__APPLE__) {
    value = native[`mason_${metric}`];
  } else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
    value = masonEngine()[metric.charAt(0).toUpperCase() + metric.slice(1)](native);
  }
  // Whole pixels, as on the web.
  return Math.round(value || 0);
}

/** NaN keeps an axis; `relative` is a scrollBy, which snaps in its own direction. Before the native view exists, the request is kept for `initNativeView`. */
function nativeScrollTo(view: any, left: number, top: number, smooth: boolean, relative = false) {
  const native = view[native_];
  if (!native) {
    const pending = (view._masonPendingScroll ??= { left: NaN, top: NaN, smooth });
    if (!isNaN(left)) pending.left = left;
    if (!isNaN(top)) pending.top = top;
    pending.smooth = smooth;
    return;
  }
  if (__ANDROID__) {
    const { WebScroll } = org.nativescript.mason.masonkit;
    const [x, y] = [left, top].map((v) => (isNaN(v) ? NaN : masonLayout.toDevicePixels(v)));
    if (relative) WebScroll.scrollRelative(native, x, y, smooth);
    else WebScroll.scrollTo(native, x, y, smooth);
  } else if (__APPLE__) {
    if (relative) native.mason_scrollRelative(left, top, smooth);
    else native.mason_scrollTo(left, top, smooth);
  } else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
    masonEngine()[relative ? 'ScrollRelative' : 'ScrollTo'](native, left, top, smooth);
  }
}

/** Non-finite scroll coordinates become 0, as on the web. */
function scrollCoordinate(value: unknown): number {
  const n = Number(value);
  return Number.isFinite(n) ? n : 0;
}

function findOwnerForNativeView(owner: any, nativeView: any): ViewBase | NSViewBase | null {
  if (!owner || !nativeView) return null;

  const ownNativeView = nativeViewFor(owner);
  if (ownNativeView === nativeView || owner?.[native_] === nativeView) return owner;
  // Generated elements aren't in the document: a hit on one is on its element.
  if ((owner._before && nativeViewFor(owner._before) === nativeView) || (owner._after && nativeViewFor(owner._after) === nativeView)) return owner;

  // A recycling list keeps its rows apart from its children.
  for (const children of [owner._children ?? owner._viewChildren, owner._cells?.keys()]) {
    for (const child of children ?? []) {
      const match = findOwnerForNativeView(child, nativeView);
      if (match) return match;
    }
  }

  return null;
}

export const textContentProperty = new CoercibleProperty<ViewBase, string>({
  name: 'textContent',
  affectsLayout: true,
  defaultValue: '',
  coerceValue: (_target, value) => (value == null ? '' : String(value)),
});

declare module '@nativescript/core/ui/styling/style' {
  interface Style {
    filter: string;
    border: string;
    boxSizing: BoxSizing;
    display: Display;
    position: Position;
    flexDirection: FlexDirection;
    // @ts-ignore
    flex: string | 'auto' | 'none' | number | 'initial';
    // @ts-ignore
    maxWidth: LengthAuto;
    // @ts-ignore
    maxHeight: LengthAuto;
    inset: LengthAuto;
    left: LengthAuto;
    right: LengthAuto;
    top: LengthAuto;
    bottom: LengthAuto;
    gridGap: Gap;
    // @ts-ignore
    gap: Gap;
    // @ts-ignore
    rowGap: Length;
    // @ts-ignore
    columnGap: Length;
    aspectRatio: number;
    // @ts-ignore
    flexFlow: string;
    justifyItems: JustifyItems;
    justifySelf: JustifySelf;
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
    overflow: Overflow | `${Overflow} ${Overflow}`;
    overflowX: Overflow;
    overflowY: Overflow;
    scrollBarWidth: Length;
    verticalAlign: VerticalAlign;
    textWrap: 'nowrap' | 'wrap' | 'balance';
    textOverFlow: 'clip' | 'ellipsis' | `${string}`;
    float: Float;
    clear: Clear;
    // @ts-ignore
    cornerShape: string;
    transform: string;
  }
}

function masonLength<T>(value: T): T | string {
  return isCssLength(value) ? value.css : value;
}

/** A core `Length` (number of dip, or `{ value, unit }`) as a CSS string. */
function lengthToCssString(value: CoreTypes.LengthType | string | undefined | null): string {
  if (value == null) {
    return '0';
  }
  if (typeof value === 'string') {
    return value;
  }
  if (typeof value === 'number') {
    return `${value}px`;
  }
  const unit = (value as { unit?: string }).unit;
  const amount = (value as { value?: number }).value ?? 0;
  return unit === '%' ? `${amount * 100}%` : `${amount}px`;
}

/**
 * A core colour value as a CSS string. Duck-typed rather than
 * `instanceof Color` on purpose: a `Color` can arrive from a different
 * `@nativescript/core` copy, where `instanceof` fails.
 */
function colorToCssString(value: unknown): string {
  if (value == null) {
    return 'transparent';
  }
  if (typeof value === 'string') {
    return value;
  }
  const hex = (value as { hex?: string }).hex;
  if (typeof hex === 'string') {
    return hex;
  }
  return String(value);
}

function backgroundImageToCssString(value: unknown): string {
  const gradient = value as { angle?: number; colorStops?: { color: unknown; offset?: { value: number } }[] };
  if (value && typeof value === 'object' && typeof gradient.angle === 'number' && Array.isArray(gradient.colorStops)) {
    const stops = gradient.colorStops.map((stop) => (stop.offset ? `${colorToCssString(stop.color)} ${stop.offset.value * 100}%` : colorToCssString(stop.color)));
    return `linear-gradient(${gradient.angle}rad, ${stops.join(', ')})`;
  }
  return value == null ? 'none' : String(value);
}

// Windows raises no pressed state natively, so :active follows the pointer, as core's Button does.
const WINDOWS_ACTIVE_STATES = ['active', 'highlighted'];

function onWindowsActiveTouch(args: TouchGestureEventData) {
  if (args.action === 'down') {
    for (const state of WINDOWS_ACTIVE_STATES) (args.object as any)._addVisualState(state);
  } else if (args.action === 'up' || args.action === 'cancel') {
    clearWindowsActive(args.object);
  }
}

// Core's touch gesture reports no cancel, and a release outside the view isn't delivered to it.
function onWindowsActiveLeave(args: EventData) {
  clearWindowsActive(args.object);
}

function clearWindowsActive(view: any) {
  for (const state of WINDOWS_ACTIVE_STATES) view._removeVisualState(state);
}

const ACTIVE_EVENTS = ['pointerdown', 'pointerup', 'pointercancel'];
const HOVER_EVENTS = ['pointerenter', 'pointerleave'];

function onPointerActive(this: any, event: { type: string }) {
  for (const state of WINDOWS_ACTIVE_STATES) event.type === 'pointerdown' ? this._addVisualState(state) : this._removeVisualState(state);
}

function onPointerHover(this: any, event: { type: string; pointerType?: string }) {
  if (event.type !== 'pointerenter') this._removeVisualState('hover');
  else if (event.pointerType !== 'touch') this._addVisualState('hover');
}

function onWindowsHoverEnter(args: EventData) {
  (args.object as any)._addVisualState('hover');
}

function onWindowsHoverLeave(args: EventData) {
  (args.object as any)._removeVisualState('hover');
}

function onWindowsFocus(this: any) {
  this._addVisualState('focus');
}

function onWindowsBlur(this: any) {
  this._removeVisualState('focus');
}

function onWindowsFocusVisible(this: any) {
  if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__) || masonEngine().IsFocusVisible?.(this._view)) this._addVisualState('focus-visible');
}

function onWindowsFocusVisibleEnd(this: any) {
  this._removeVisualState('focus-visible');
}

function onWindowsFocusIn(this: any) {
  this._addVisualState('focus-within');
}

function onWindowsFocusOut(this: any, event: FocusEvent) {
  let to = event.relatedTarget;
  while (to && to !== this) to = to.parent;
  if (!to) this._removeVisualState('focus-within');
}

export function windowsNativeOf(child: any) {
  return child?.nativeViewProtected ?? child?._view;
}

/**
 * iOS: sets the frame of a Mason root, a Mason view whose parent is a core view. Core leaves
 * the safe area to each view (`View._modifyNativeViewFrame`), so the root honours
 * `iosOverflowSafeArea` the same way: when the frame grows past the safe area it lays out
 * again at the new size. Like core views, it raises `layoutChanged` when the frame changes.
 */
/** Reports the device px size `mason_measure` returns, packed as width * 2^24 + height. */
export function setMeasuredFromNative(view: any, packed: number): void {
  const width = Math.floor(packed / 16777216);
  view.setMeasuredDimension(width, packed - width * 16777216);
}

export function setRootNativeViewFrame(view: any, nativeView: any, frame: CGRect): void {
  // Place the view before adjusting, as core does: the safe-area math reads its
  // position on screen, and a stale one applied the insets twice.
  nativeView.frame = frame;
  const adjusted: CGRect = view.applySafeAreaInsets(frame) ?? frame;
  if (!CGRectEqualToRect(adjusted, frame)) {
    nativeView.frame = adjusted;
  }
  if (!CGRectEqualToRect(adjusted, frame)) {
    // Each measure pass lays the root out at the safe-area size again, so check the
    // computed size rather than whether the frame changed.
    const width = masonLayout.toDevicePixels(adjusted.size.width);
    const height = masonLayout.toDevicePixels(adjusted.size.height);
    const layout = view.ios.node.computedLayout;
    if (Math.round(layout.width) !== Math.round(width) || Math.round(layout.height) !== Math.round(height)) {
      view.ios.mason_computeWithSize(width, height);
      view.ios.mason_markRootComputeAppliedWithSize(width, height);
    }
  }
  const previous: CGRect | undefined = view._masonRootFrame;
  if (!previous || !CGRectEqualToRect(previous, adjusted)) {
    view._masonRootFrame = adjusted;
    view._raiseLayoutChangedEvent();
  }
}

const TEARDOWN_SLICE_MS = 8;
// Reading the clock costs more than a teardown on some devices.
const TEARDOWNS_PER_CLOCK_READ = 16;

// Mason roots whose requestLayout already climbed to the page in this turn.
let climbedRoots: Set<any> | null = null;

function markClimbed(root: any) {
  if (!climbedRoots) {
    climbedRoots = new Set();
    queueMicrotask(() => (climbedRoots = null));
  }
  climbedRoots.add(root);
}

// A layout in between clears core's flag, so the next request climbs again.
function climbedThisTurn(root: any): boolean {
  return !!climbedRoots?.has(root) && !!root.isLayoutRequested;
}

// Core caches one default-padding Rect per class but reads its four Java fields for every view.
const defaultPaddings = new WeakMap<object, { top: number; right: number; bottom: number; left: number }>();

let windowsInnerHTML: ((view: any, html: string) => void) | undefined;

export function setWindowsInnerHTML(build: (view: any, html: string) => void) {
  windowsInnerHTML = build;
}

export interface ViewBase extends AriaAttributes {}
export class ViewBase extends CustomLayoutView implements AddChildFromBuilder {
  textContent: string;
  _children: (NSView | { text?: string } | TextNode)[] = [];
  [isMasonView_] = false;

  _masonPendingTeardown = false;
  private static _pendingTeardowns: ViewBase[] = [];
  private static _teardownScheduled = false;

  public _tearDownUI(force?: boolean): void {
    if (__WINDOWS__ && this.parent && !(this.parent as any)[isMasonView_] && (this as any)[native_]) masonEngine().ReleaseRoot?.((this as any)[native_]);
    if ((__ANDROID__ || __APPLE__ || __WINDOWS__ || __LINUX__ || __HARMONYOS__) && !force && !this.reusable && this._context && this.nativeViewProtected) {
      // A keyed move tears down and re-adds within one patch. Detach only this
      // element and defer the recursive teardown; _setupUI cancels it on re-attach.
      if (this.parent) {
        this.parent._removeViewFromNativeVisualTree(this);
      }
      this._masonPendingTeardown = true;
      ViewBase._pendingTeardowns.push(this);
      if (!ViewBase._teardownScheduled) {
        ViewBase._teardownScheduled = true;
        setTimeout(() => ViewBase._drainTeardowns(), 0);
      }
      return;
    }
    super._tearDownUI(force);
  }

  public _setupUI(context?: any, atIndex?: number, parentIsLoaded?: boolean): void {
    if ((__ANDROID__ || __APPLE__ || __WINDOWS__ || __LINUX__ || __HARMONYOS__) && this._masonPendingTeardown) {
      this._masonPendingTeardown = false;
      if (this._context === context) {
        // core 9.1 renamed mIsRootView to the private _isRootView
        const isRootView = (this as any)._isRootView ?? (this as any).mIsRootView;
        if (!isRootView && this.parent && !this._isAddedToNativeVisualTree) {
          const nativeIndex = this.parent._childIndexToNativeChildIndex(atIndex ?? -1);
          this._isAddedToNativeVisualTree = this.parent._addViewToNativeVisualTree(this, nativeIndex);
        }
        return;
      }
    }
    super._setupUI(context, atIndex, parentIsLoaded);
  }

  // The desktop platforms and HarmonyOS place children natively themselves; core's own insert and remove are skipped.
  public _addViewToNativeVisualTree(child: any, atIndex = -1): boolean {
    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__)) return super._addViewToNativeVisualTree(child, atIndex);
    const native = windowsNativeOf(child);
    if (!native) return false;
    const index = this._windowsNativeIndexOf(child, atIndex);
    child._isMasonChild = true;
    this._windowsInsertContent(native, index);
    this._masonAdoptForeign(child);
    return true;
  }

  public _removeViewFromNativeVisualTree(child: any): void {
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      this._windowsRemoveContent(windowsNativeOf(child));
      child._isMasonChild = false;
      this._masonForgetNativeChild(child);
      return;
    }
    releaseForeignLayout(child);
    super._removeViewFromNativeVisualTree(child);
  }

  _setDefaultPaddings(insets: any): void {
    if (__ANDROID__ && insets) {
      let paddings = defaultPaddings.get(insets);
      if (!paddings) {
        paddings = { top: insets.top, right: insets.right, bottom: insets.bottom, left: insets.left };
        defaultPaddings.set(insets, paddings);
      }
      insets = paddings;
    }
    super._setDefaultPaddings(insets);
  }

  /** Core's bookkeeping for a child this container has already removed natively. */
  _masonForgetNativeChild(child: any): void {
    if (__HARMONYOS__ && !child[isMasonView_]) (masonEngine() as any).UnbindView(child);
    releaseForeignLayout(child);
    child._isAddedToNativeVisualTree = false;
  }

  /** Mirror a plain child's CSS layout into its Mason leaf; containers call this after the native insert. */
  _masonAdoptForeign(child: any): void {
    if (__HARMONYOS__ && !child[isMasonView_]) (masonEngine() as any).BindView(child);
    adoptForeignLayout(child);
  }

  // Linux and HarmonyOS: Mason places nested elements natively, so their bounds come from its layout.
  public _getCurrentLayoutBounds(): { left: number; top: number; right: number; bottom: number } {
    const native = (__LINUX__ || __HARMONYOS__) && (this.parent as any)?.[isMasonView_] ? (this as any)[native_] : null;
    if (native?.Layout) {
      const l = native.Layout();
      const px = __HARMONYOS__ ? Utils.layout.getDisplayDensity() : 1;
      return { left: l.x * px, top: l.y * px, right: (l.x + l.width) * px, bottom: (l.y + l.height) * px };
    }
    return super._getCurrentLayoutBounds();
  }

  // Linux and HarmonyOS: one native call computes the tree for core's specs.
  public onMeasure(widthMeasureSpec: number, heightMeasureSpec: number): void {
    const native = __LINUX__ || __HARMONYOS__ ? (this as any)[native_] : null;
    if (native?.Measure) {
      const size = native.Measure(widthMeasureSpec, heightMeasureSpec);
      this.setMeasuredDimension(Math.ceil(size.width), Math.ceil(size.height));
      return;
    }
    super.onMeasure(widthMeasureSpec, heightMeasureSpec);
  }

  private _masonFinishTeardown() {
    if (!this._masonPendingTeardown) {
      return;
    }
    this._masonPendingTeardown = false;
    super._tearDownUI(true);
  }

  private static _drainTeardowns() {
    ViewBase._teardownScheduled = false;
    const deadline = Date.now() + TEARDOWN_SLICE_MS;
    let done = 0;
    while (ViewBase._pendingTeardowns.length > 0) {
      const view = ViewBase._pendingTeardowns.shift();
      view._masonFinishTeardown();
      if (++done % TEARDOWNS_PER_CLOCK_READ === 0 && Date.now() >= deadline) {
        break;
      }
    }
    if (ViewBase._pendingTeardowns.length > 0) {
      ViewBase._teardownScheduled = true;
      setTimeout(() => ViewBase._drainTeardowns(), 0);
    }
  }

  /**
   * Enable or disable CSS Preflight (web-normalised / Tailwind-like) defaults
   * for the entire Mason tree.
   *
   * When `true` every element starts from a clean, browser-normalised slate:
   *  - `box-sizing: border-box`
   *  - `margin: 0`, `padding: 0`, `border-width: 0`
   *  - `background: transparent`
   *  - `list-style: none` on `<ul>` / `<ol>`
   *  - `display: block` on `<img>` (replaced elements)
   *
   * This is a **tree-global** flag; it should ideally be set **before** views are
   * created so that all new nodes inherit the preflight baseline.  Changing it
   * after views have been created re-seeds the arena defaults but does not
   * retroactively restyle individually modified nodes.
   *
   * @example
   * ```ts
   * import { ViewBase } from '@triniwiz/nativescript-masonkit';
   * ViewBase.preflight = true; // enable at app startup
   * ```
   */
  static get preflight(): boolean {
    return Tree.instance.preflight;
  }

  static set preflight(value: boolean) {
    Tree.instance.preflight = value;
  }

  [isTextChild_] = false;
  [isText_] = false;

  [pseudoStyles_]: {
    active?: Style;
    focus?: Style;
    blur?: Style;
    hover?: Style;
    disabled?: Style;
  } = {};

  constructor() {
    super();
    // `width`/`height` are core CssAnimationProperties whose stylesheet accessor
    // is non-configurable, so units Mason understands but core does not (`vh`,
    // `rem`, `pt`, …) have to be resolved on this view's own Style object.
    installMasonSizeUnits(this.style);
    if (__ANDROID__) {
      (this as any)._isPaddingRelative = false;
    }
    // Core's ContainerView defaults this to true: the view extends under the
    // status bar and home indicator, and core layouts pad their children by
    // the insets. Mason lays children out from its own style, so a root kept
    // that default drew its content under the bars. As on the web, content
    // stays in the safe area; set it to true for a full-bleed root (like
    // `viewport-fit=cover`) and pad it yourself.
    this.iosOverflowSafeArea = false;
  }

  get innerHTML() {
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) return (this as any)._windowsInnerHTML ?? '';
    //@ts-ignore
    const nativeView = this._view as any;
    if (__ANDROID__) {
      if (nativeView && nativeView.getInnerHTML) {
        return nativeView.getInnerHTML();
      }
    }
    if (__APPLE__) {
      if (nativeView && nativeView.mason_innerHTML) {
        return nativeView.mason_innerHTML;
      }
    }

    return '';
  }

  set innerHTML(value: string) {
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      (this as any)._windowsInnerHTML = value ?? '';
      windowsInnerHTML?.(this, value ?? '');
      return;
    }
    //@ts-ignore
    const nativeView = this._view as any;
    if (__ANDROID__) {
      if (nativeView && nativeView.setInnerHTML) {
        nativeView.setInnerHTML(value);
      }
    }
    if (__APPLE__) {
      // The getter returns "" until markup is set, so test for the property, not its value.
      if (nativeView && 'mason_innerHTML' in nativeView) {
        nativeView.mason_innerHTML = value;
      }
    }
    this._restoreGenerated();
  }

  private _rememberNativeOwner(nativeView = nativeViewFor(this)) {
    if (!nativeView) return;
    try {
      nativeView.__masonOwner = new WeakRef(this);
    } catch (_) {
      // Some host objects do not accept expandos; fallback tree matching still works.
    }
  }

  /**
   * Returns the top-most Mason/NativeScript element at a point in this view's
   * visible local coordinate space, similar to the browser's elementFromPoint().
   * `x` and `y` are CSS pixels (dips) on every platform, the unit touch events report.
   */
  public elementFromPoint(x: number, y: number): ViewBase | NSViewBase | null {
    const nativeView = nativeViewFor(this) ?? (this as any)._view;
    if (!nativeView) return null;

    this._rememberNativeOwner(nativeView);

    let nativeHit: any = null;
    if (__ANDROID__ && typeof nativeView.elementFromPoint === 'function') {
      // Android views hit-test in device pixels.
      nativeHit = nativeView.elementFromPoint(masonLayout.toDevicePixels(x), masonLayout.toDevicePixels(y));
    } else if (__APPLE__) {
      const hitTest = nativeView.mason_elementFromPointY ?? nativeView.mason_elementFromPoint ?? nativeView.elementFromPoint;
      if (typeof hitTest === 'function') {
        nativeHit = hitTest.call(nativeView, x, y);
      }
    } else if ((__WINDOWS__ || __LINUX__ || __HARMONYOS__) && typeof masonEngine().ElementFromPoint === 'function') {
      nativeHit = masonEngine().ElementFromPoint(nativeView, x, y);
    }

    if (!nativeHit) return null;
    const known = nativeOwnerFor(nativeHit);
    if (known) return known;
    // Owners are remembered on first hit rather than for every view at init.
    const found = findOwnerForNativeView(this, nativeHit);
    (found as any)?._rememberNativeOwner?.(nativeHit);
    return found;
  }

  // Scrolling. Size reads run a pending layout first; "scroll"/"scrollend" are only raised for
  // an element with a listener.

  /** Vertical scroll offset; setting it scrolls, clamped to the scroll range. */
  get scrollTop(): number {
    return nativeScrollOffset(this, true);
  }

  set scrollTop(value: number) {
    nativeScrollTo(this, NaN, scrollCoordinate(value), false);
  }

  /** Horizontal scroll offset; setting it scrolls, clamped to the scroll range. */
  get scrollLeft(): number {
    return nativeScrollOffset(this, false);
  }

  set scrollLeft(value: number) {
    nativeScrollTo(this, scrollCoordinate(value), NaN, false);
  }

  /** Content width, at least `clientWidth`. */
  get scrollWidth(): number {
    return nativeScrollMetric(this, 'scrollWidth');
  }

  /** Content height, at least `clientHeight`. */
  get scrollHeight(): number {
    return nativeScrollMetric(this, 'scrollHeight');
  }

  /** Padding box width. */
  get clientWidth(): number {
    return nativeScrollMetric(this, 'clientWidth');
  }

  /** Padding box height. */
  get clientHeight(): number {
    return nativeScrollMetric(this, 'clientHeight');
  }

  /** The smallest box around the element in its window, transforms and scrolling included. */
  getBoundingClientRect(): DOMRect {
    return boundingRect(this);
  }

  /** One box, or one for each line of an inline element; none while the element isn't shown. */
  getClientRects(): DOMRect[] {
    return clientRects(this);
  }

  /** The nearest positioned ancestor, else the outermost Mason element, which `offsetLeft` and `offsetTop` count from. */
  get offsetParent(): ViewBase | null {
    return offsetParentOf(this);
  }

  get offsetLeft(): number {
    return Math.round(offsetBox(this, this.offsetParent).left);
  }

  get offsetTop(): number {
    return Math.round(offsetBox(this, this.offsetParent).top);
  }

  /** The border box before transforms. */
  get offsetWidth(): number {
    return Math.round(offsetBox(this).width);
  }

  get offsetHeight(): number {
    return Math.round(offsetBox(this).height);
  }

  /** Left border width. */
  get clientLeft(): number {
    return Math.round(offsetBox(this).border[3]);
  }

  /** Top border width. */
  get clientTop(): number {
    return Math.round(offsetBox(this).border[0]);
  }

  scrollTo(options?: ScrollToOptions): void;
  scrollTo(x: number, y: number): void;
  scrollTo(xOrOptions?: number | ScrollToOptions, y?: number): void {
    if (xOrOptions !== null && typeof xOrOptions === 'object') {
      const { left, top, behavior } = xOrOptions;
      nativeScrollTo(this, left === undefined ? NaN : scrollCoordinate(left), top === undefined ? NaN : scrollCoordinate(top), behavior === 'smooth');
    } else {
      nativeScrollTo(this, scrollCoordinate(xOrOptions), scrollCoordinate(y), false);
    }
  }

  scroll(options?: ScrollToOptions): void;
  scroll(x: number, y: number): void;
  scroll(xOrOptions?: number | ScrollToOptions, y?: number): void {
    this.scrollTo(xOrOptions as any, y as any);
  }

  scrollBy(options?: ScrollToOptions): void;
  scrollBy(x: number, y: number): void;
  scrollBy(xOrOptions?: number | ScrollToOptions, y?: number): void {
    let dx: number;
    let dy: number;
    let smooth = false;
    if (xOrOptions !== null && typeof xOrOptions === 'object') {
      dx = scrollCoordinate(xOrOptions.left);
      dy = scrollCoordinate(xOrOptions.top);
      smooth = xOrOptions.behavior === 'smooth';
    } else {
      dx = scrollCoordinate(xOrOptions);
      dy = scrollCoordinate(y);
    }
    // Relative to a request still waiting for the native view, if any.
    const pending = this._masonPendingScroll;
    const left = !dx ? NaN : (pending && !isNaN(pending.left) ? pending.left : this.scrollLeft) + dx;
    const top = !dy ? NaN : (pending && !isNaN(pending.top) ? pending.top : this.scrollTop) + dy;
    nativeScrollTo(this, left, top, smooth, true);
  }

  /** Scrolls the scroll containers above this element so it's visible. */
  scrollIntoView(arg?: boolean | ScrollIntoViewOptions): void {
    const native = (this as any)[native_];
    if (!native) return;
    flushStyleSyncs();
    const options: ScrollIntoViewOptions = arg !== null && typeof arg === 'object' ? arg : { block: arg === false ? 'end' : 'start' };
    const block = SCROLL_POSITIONS[options.block ?? 'start'] ?? 0;
    const inline = SCROLL_POSITIONS[options.inline ?? 'nearest'] ?? 3;
    const smooth = options.behavior === 'smooth';
    if (__ANDROID__) {
      org.nativescript.mason.masonkit.WebScroll.scrollIntoView(native, block, inline, smooth);
    } else if (__APPLE__) {
      native.mason_scrollIntoView(block, inline, smooth);
    } else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      masonEngine().ScrollIntoView(native, block, inline, smooth);
    }
  }

  _pendingEventsRegistration: Array<{ arg: string; callback: any; thisArg?: any }> = [];

  [nativeListeners_]: NativeListener[] | undefined;

  _registerNativeEvent(arg: string, callback: any, thisArg?: any) {
    if (!this[native_]) {
      this._pendingEventsRegistration.push({ arg, callback, thisArg });
      return;
    }
    //@ts-ignore
    if (this._view) {
      const registration: NativeListener = { arg, callback, thisArg, id: undefined };
      (this[nativeListeners_] ??= []).push(registration);
      if (__ANDROID__) {
        const ref = new WeakRef(this);
        const cb = new kotlin.jvm.functions.Function1({
          invoke(event: org.nativescript.mason.masonkit.events.Event) {
            const owner = ref.get();
            if (owner) {
              const ret: any = wrapNativeEvent(arg);
              ret[native_] = event;
              ret._target = owner;
              callback.call(thisArg || owner, ret);
            }
          },
        });

        //@ts-ignore
        const id = (this._view as never as org.nativescript.mason.masonkit.Element).addEventListener(arg, cb);

        registration.id = id;
      }
      if (__APPLE__) {
        //@ts-ignore
        const id = (this._view as NSObject).mason_addEventListener(arg, (event: any) => {
          const ret: any = wrapNativeEvent(arg);
          ret[native_] = event;
          ret._target = this;
          callback.call(thisArg || this, ret);
        });

        registration.id = id;
      }
      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
        if (typeof masonEngine().AddEventListener === 'function') {
          const ref = new WeakRef(this);
          const listener = masonDelegate('NativeScript.Mason.EventListener', (event: any) => {
            const owner = ref.deref();
            if (!owner) return;
            const ret: any = wrapNativeEvent(arg);
            ret[native_] = event;
            ret._target = owner;
            callback.call(thisArg || owner, ret);
          });
          registration.id = masonEngine().AddEventListener((this as any)._view, arg, listener);
          registration.listener = listener;
        } else if (arg === 'click' || arg === 'tap') {
          try {
            const NSWinRT_: any = (globalThis as any).NSWinRT;
            // Xbox runs UWP's system XAML (Windows.UI.*) rather than WinUI 3 (Microsoft.UI.*).
            const onXbox = typeof __XBOX__ !== 'undefined' && __XBOX__;
            const root = onXbox ? 'Windows' : 'Microsoft';
            const MUX: any = (globalThis as any)[root];
            const owner = this;
            const view: any = (this as any)._view;
            const delegate = NSWinRT_.asDelegate(`${root}.UI.Xaml.Input.TappedEventHandler`, (_sender: any, _e: any) => {
              const ret: any = {};
              ret[native_] = _e;
              ret._target = owner;
              callback.call(thisArg || owner, ret);
            });
            if (view.Background == null && MUX?.UI?.Xaml?.Media?.SolidColorBrush) {
              view.Background = new MUX.UI.Xaml.Media.SolidColorBrush(MUX.UI.Colors.Transparent);
            }

            const tappedEvent = MUX?.UI?.Xaml?.UIElement?.TappedEvent ?? view.TappedEvent;
            let attached = false;
            if (tappedEvent && typeof view.AddHandler === 'function') {
              try {
                view.AddHandler(tappedEvent, delegate, true);
                registration.tapped = tappedEvent;
                attached = true;
              } catch (_e) {}
            }
            if (!attached) {
              view.Tapped = delegate;
            }
            registration.id = delegate;
          } catch (_) {}
        } else if (typeof (this as any)._view.AddEventListener === 'function') {
          const ref = new WeakRef(this);
          const listener = masonDelegate('NativeScript.Mason.EventListener', (event: any) => {
            const owner = ref.deref();
            if (!owner) return;
            const ret: any = wrapNativeEvent(arg);
            ret[native_] = event;
            ret._target = owner;
            callback.call(thisArg || owner, ret);
          });
          registration.id = (this as any)._view.AddEventListener(arg, listener);
          // Held so the delegate isn't collected.
          registration.listener = listener;
        }
      }
    }
  }

  _unregisterNativeEvent(arg: string, callback: any, thisArg?: any) {
    if (!this[native_]) {
      this._pendingEventsRegistration = this._pendingEventsRegistration.filter((registration) => {
        return !(registration.arg === arg && registration.callback === callback && registration.thisArg === thisArg);
      });
      return;
    }
    const listeners = this[nativeListeners_];
    const index = listeners?.findIndex((l) => l.arg === arg && l.callback === callback && l.thisArg === thisArg) ?? -1;
    if (index < 0) return;
    const { id, listener, tapped } = listeners.splice(index, 1)[0];
    //@ts-ignore
    if (this._view) {
      if (__ANDROID__) {
        if (id) {
          //@ts-ignore
          const removed = (this._view as org.nativescript.mason.masonkit.Element).removeEventListener(arg, id);
        }
      }
      if (__APPLE__) {
        if (id) {
          //@ts-ignore
          const removed = (this._view as NSObject).mason_removeEventListenerId(arg, id);
        }
      }
      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
        if (id && listener && !tapped) {
          masonEngine().RemoveEventListener((this as any)._view, arg, id);
        } else if (id && (arg === 'click' || arg === 'tap')) {
          try {
            const view: any = (this as any)._view;
            if (tapped && typeof view.RemoveHandler === 'function') {
              view.RemoveHandler(tapped, id);
            } else if (view) {
              view.Tapped = null;
            }
          } catch (_) {}
        } else if (id && typeof (this as any)._view.RemoveEventListener === 'function') {
          (this as any)._view.RemoveEventListener(arg, id);
        }
      }
    }
  }

  [touchAction_]: number | undefined;

  /** Hands `touch-action` to the native node, where the scroll views read it. */
  _applyTouchAction() {
    const flags = this[touchAction_];
    const native = this[native_] as any;
    if (flags === undefined || !native) return;
    if (__HARMONYOS__) {
      mason_ohos_set_touch_action(native, flags);
      return;
    }
    const node = nativeNodeOf(this, native);
    if (node) node.touchAction = flags;
  }

  [pointerEvents_]: number | undefined;

  /** Hands `pointer-events` to the native element: `none` (1) leaves it out of hit testing. */
  _applyPointerEvents() {
    const value = this[pointerEvents_];
    const native = this[native_] as any;
    if (value === undefined || !native) return;
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      masonEngine().SetPointerEvents?.(native, value);
      return;
    }
    const node = nativeNodeOf(this, native);
    if (node) node.pointerEvents = value;
  }

  [userSelect_]: number | undefined;

  _applyUserSelect() {
    const value = this[userSelect_];
    const native = this[native_] as any;
    if (value === undefined || !native) return;
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      masonEngine().SetUserSelect?.(native, value);
      return;
    }
    const node = nativeNodeOf(this, native);
    if (node) node.userSelect = value;
  }

  [cursor_]: string | undefined;

  /** The cursor the tag has in HTML when its style sets none. */
  _defaultCursor(): string {
    return '';
  }

  _applyCursor() {
    const native = this[native_] as any;
    if (!native) return;
    const cursor = this[cursor_] || this._defaultCursor();
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) masonEngine().SetCursor?.(native, cursor);
    else if (__APPLE__) native.mason_setCursor?.(cursor);
  }

  [title_]: string | undefined;

  /** The tooltip shown on hover on the desktop, and what a screen reader adds to the element's name. */
  get title(): string {
    return this[title_] ?? '';
  }

  set title(value: string) {
    this[title_] = value == null ? '' : String(value);
    this._applyTitle();
    if (!__WINDOWS__ && !__LINUX__ && !__HARMONYOS__) applyAria(this, 'aria-description');
  }

  _applyTitle() {
    const native = this[native_] as any;
    if (!native) return;
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) masonEngine().SetTitle?.(native, this[title_]);
    else if (__APPLE__) native.mason_setTitle?.(this[title_]);
  }

  [aria_]: any;
  /** Whether the tag has a role or level of its own, for `_ariaDefault`. */
  _hasAriaDefaults: boolean;

  _ariaDefault(attribute: string): string | undefined {
    return undefined;
  }

  [tabIndex_]: number | undefined;

  /** What `tabIndex` reads without a `tabindex`: 0 for elements that take focus by themselves. */
  _defaultTabIndex(): number {
    return -1;
  }

  /** As on the web: 0 or more makes the element a Tab stop, negative leaves it to clicks and `focus()`. */
  get tabIndex(): number {
    return this[tabIndex_] ?? this._defaultTabIndex();
  }

  set tabIndex(value: number) {
    const blank = value == null || (typeof value === 'string' && (value as string).trim() === '');
    const numeric = blank ? NaN : Number(value);
    this[tabIndex_] = Number.isFinite(numeric) ? Math.trunc(numeric) || 0 : undefined;
    this._applyTabIndex();
  }

  get tabindex(): number {
    return this.tabIndex;
  }

  set tabindex(value: number) {
    this.tabIndex = value;
  }

  _applyTabIndex() {
    const native = this[native_] as any;
    if (!native || __ANDROID__) return;
    const index = this[tabIndex_] ?? (this._defaultTabIndex() < 0 ? NO_TAB_INDEX : 0);
    if (__APPLE__) native.mason_setTabIndex?.(index);
    else masonEngine().SetTabIndex?.(native, index);
  }

  focus(): boolean {
    const native = this[native_] as any;
    if (__APPLE__) return native?.mason_focus ? native.mason_focus() : super.focus();
    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__)) return super.focus();
    return native ? !!masonEngine().Focus?.(native) : false;
  }

  blur(): void {
    const native = this[native_] as any;
    if (!native) return;
    if (__ANDROID__) native.clearFocus();
    else if (__APPLE__) native.mason_blur?.();
    else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) masonEngine().Blur?.(native);
  }

  /** Clicks the element from code: its `click` listeners run, then what a click on it does. */
  click(): void {
    if (isControl(this) && !this.isEnabled) return;
    const event = fireEvent(this, 'click', { button: 0, detail: 0 }, { cancelable: true });
    if (!event.defaultPrevented) this._clickAction();
  }

  /** What the native control does when clicked, for the ones that don't listen for `click`. */
  _clickAction(): void {}

  /** Pointer events for `pointerId` target this element until it's released or the pointer goes up. */
  setPointerCapture(pointerId: number): void {
    const native = this[native_] as any;
    if (!native) return;
    let ok = false;
    if (__ANDROID__) ok = native.setPointerCapture(pointerId);
    else if (__APPLE__) ok = native.mason_setPointerCapture(pointerId);
    else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) ok = !!masonEngine().SetPointerCapture?.(native, pointerId);
    if (!ok) {
      // The DOM throws NotFoundError for a pointer that isn't active.
      const error = new Error(`No active pointer with the id ${pointerId}`);
      error.name = 'NotFoundError';
      throw error;
    }
  }

  releasePointerCapture(pointerId: number): void {
    const native = this[native_] as any;
    if (!native) return;
    if (__ANDROID__) native.releasePointerCapture(pointerId);
    else if (__APPLE__) native.mason_releasePointerCapture(pointerId);
    else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) masonEngine().ReleasePointerCapture?.(native, pointerId);
  }

  hasPointerCapture(pointerId: number): boolean {
    const native = this[native_] as any;
    if (!native) return false;
    if (__ANDROID__) return native.hasPointerCapture(pointerId);
    if (__APPLE__) return native.mason_hasPointerCapture(pointerId);
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) return !!masonEngine().HasPointerCapture?.(native, pointerId);
    return false;
  }

  _masonPendingScroll: { left: number; top: number; smooth: boolean } | undefined;

  initNativeView(): void {
    super.initNativeView();
    this._applyTouchAction();
    this._applyPointerEvents();
    this._applyUserSelect();
    if (this[tabIndex_] !== undefined) this._applyTabIndex();
    if (this[cursor_]) this._applyCursor();
    if (this[title_]) this._applyTitle();
    if (this[aria_] || this._hasAriaDefaults) applyAllAria(this);
    const scroll = this._masonPendingScroll;
    if (scroll) {
      this._masonPendingScroll = undefined;
      nativeScrollTo(this, scroll.left, scroll.top, scroll.smooth);
    }
    if (this._pendingEventsRegistration.length > 0) {
      const pending = this._pendingEventsRegistration.splice(0);
      for (const registration of pending) {
        this._registerNativeEvent(registration.arg, registration.callback, registration.thisArg);
      }
    }
  }

  _setNativeViewFrame(nativeView: any, frame: CGRect): void {
    // nativeView.frame = frame;
  }

  /**
   * iOS: the views in this subtree a root's layout pass must visit (non-Mason children, which core
   * lays out, and Mason views listening to layoutChanged). The pass skips subtrees where it's 0.
   */
  _masonLayoutWork = 0;

  private _masonAddLayoutWork(delta: number) {
    // Up to the root: a non-Mason parent is laid out by core and its Mason roots keep their own count.
    let view: any = this;
    while (view?.[isMasonView_]) {
      view._masonLayoutWork += delta;
      view = view.parent;
    }
  }

  private _masonListensToLayout(): boolean {
    return this.hasListeners(NSView.layoutChangedEvent);
  }

  public _addViewCore(view: any, atIndex?: number) {
    // Before setup: listeners the child gains while loading add themselves through `parent`.
    if (__APPLE__) {
      const work = view?.[isMasonView_] ? view._masonLayoutWork : 1;
      if (work) this._masonAddLayoutWork(work);
    }
    // @ts-ignore
    super._addViewCore(view, atIndex);
  }

  public _removeViewCore(view: any) {
    // @ts-ignore
    super._removeViewCore(view);
    // After teardown: listeners removed while unloading already subtracted themselves.
    if (__APPLE__) {
      const work = view?.[isMasonView_] ? view._masonLayoutWork : 1;
      if (work) this._masonAddLayoutWork(-work);
    }
  }

  public addEventListener(arg: string, callback: any, thisArg?: any, once?: boolean) {
    arg = domEventName(arg);
    const listened = (__APPLE__ || __LINUX__ || __HARMONYOS__) && this._masonListensToLayout();
    this._addEventListener(arg, callback, thisArg, once);
    if (!listened && (__APPLE__ || __LINUX__ || __HARMONYOS__) && this._masonListensToLayout()) {
      if (__APPLE__) this._masonAddLayoutWork(1);
      if (__LINUX__ || __HARMONYOS__) this._masonWatchLayout(true);
    }
  }

  public removeEventListener(arg: string, callback: any, thisArg?: any) {
    arg = domEventName(arg);
    const listened = (__APPLE__ || __LINUX__ || __HARMONYOS__) && this._masonListensToLayout();
    this._removeEventListener(arg, callback, thisArg);
    if (listened && (__APPLE__ || __LINUX__ || __HARMONYOS__) && !this._masonListensToLayout()) {
      if (__APPLE__) this._masonAddLayoutWork(-1);
      if (__LINUX__ || __HARMONYOS__) this._masonWatchLayout(false);
    }
  }

  private _masonLayoutListener?: () => void;

  /**
   * Linux and HarmonyOS: core raises `layoutChanged` from its own layout pass, which never visits nested
   * Mason elements (they're allocated natively). Those raise `mason:layout` when they're allocated at a
   * new size instead, and the bounds come from Mason's layout.
   */
  private _masonWatchLayout(on: boolean) {
    if (!on) {
      if (this._masonLayoutListener) this._unregisterNativeEvent('mason:layout', this._masonLayoutListener);
      this._masonLayoutListener = undefined;
      return;
    }
    const ref = new WeakRef(this);
    const listener = () => {
      const owner = ref.deref();
      if (!owner || owner._masonLayoutListener !== listener) return;
      const b = owner._getCurrentLayoutBounds();
      if (owner._setCurrentLayoutBounds(b.left, b.top, b.right, b.bottom).boundsChanged) {
        owner._raiseLayoutChangedEvent();
      }
    };
    this._masonLayoutListener = listener;
    this._registerNativeEvent('mason:layout', listener);
    // The element may already be allocated, and no new allocation would report it.
    setTimeout(listener, 0);
  }

  /** The listeners that remove themselves, with what was registered in their place. */
  private _onceListeners: Array<{ arg: string; callback: any; thisArg: any; wrapped: any }> | undefined;

  private _addEventListener(arg: string, callback: any, thisArg?: any, once?: boolean) {
    let isOnce = once === true;
    if (typeof thisArg === 'boolean') {
      thisArg = undefined;
    } else if (isListenerOptions(thisArg)) {
      if (thisArg.once === true) isOnce = true;
      thisArg = undefined;
    }
    if (isOnce && typeof callback === 'function') {
      const listeners = (this._onceListeners ??= []);
      if (listeners.some((l) => l.arg === arg && l.callback === callback && l.thisArg === thisArg)) return;
      const owner = new WeakRef(this);
      const original = callback;
      callback = function (this: unknown, event: any) {
        owner.deref()?.removeEventListener(arg, original, thisArg);
        return original.call(this, event);
      };
      listeners.push({ arg, callback: original, thisArg, wrapped: callback });
    }
    if (typeof arg !== 'string') {
      super.addEventListener(arg, callback, thisArg);
      return;
    }

    const nativeEventName = masonNativeEventName(arg);
    if (nativeEventName) {
      super.addEventListener(nativeEventName, callback, thisArg);
      this._registerNativeEvent(nativeEventName, callback, thisArg);
      return;
    }

    super.addEventListener(arg, callback, thisArg);
  }

  private _removeEventListener(arg: string, callback: any, thisArg?: any) {
    if (typeof thisArg === 'boolean' || isListenerOptions(thisArg)) {
      thisArg = undefined;
    }
    const at = this._onceListeners?.findIndex((l) => l.arg === arg && l.callback === callback && l.thisArg === thisArg) ?? -1;
    if (at >= 0) callback = this._onceListeners.splice(at, 1)[0].wrapped;

    if (typeof arg === 'string') {
      const nativeEventName = masonNativeEventName(arg);
      if (nativeEventName) {
        super.removeEventListener(nativeEventName, callback, thisArg);
        this._unregisterNativeEvent(nativeEventName, callback, thisArg);
        return;
      }
    }

    super.removeEventListener(arg, callback, thisArg);
  }

  // Views with a transition take their state styles from core's cascade, where the change can play.
  private _followsStates() {
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ || declaresTransition(this);
  }

  private _applyPseudoClassStyles(pseudoClass: string, view, styles: Record<string, any>) {
    // Core re-matches the stylesheet on each state change there; no per-state style buffers.
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) return;
    if (pseudoClass && styles && pseudoClass in styles) {
      // An empty state style still turns off a button's own pressed look.
      const current = declaresTransition(this) ? {} : styles[pseudoClass];
      //@ts-ignore
      const existing = this[pseudoStyles_]?.[pseudoClass];

      const style = existing ?? Style.fromPseudo(pseudoClass, this as never, view);

      if (style) {
        for (const prop in current) {
          // ruleset props are kebab-case; Style only has camelCase accessors.
          style[toCamelCase(prop)] = current[prop];
        }
        this[pseudoStyles_][pseudoClass] = style;
      }
    }
  }

  @PseudoClassHandler('hover')
  _hoverHandler(subscribe: boolean) {
    const styles = compile(this);
    //@ts-ignore
    this._applyPseudoClassStyles('hover', this._view, styles);
    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__)) {
      this._followPointer(subscribe, 'hover', HOVER_EVENTS, onPointerHover);
    } else {
      if (subscribe) {
        this.on('mouseEnter', onWindowsHoverEnter);
        this.on('mouseLeave', onWindowsHoverLeave);
      } else {
        this.off('mouseEnter', onWindowsHoverEnter);
        this.off('mouseLeave', onWindowsHoverLeave);
        (this as any)._removeVisualState('hover');
      }
    }
  }

  @PseudoClassHandler('highlighted', 'pressed', 'active')
  _handler(subscribe: boolean) {
    const styles = compile(this);
    //@ts-ignore
    this._applyPseudoClassStyles('active', this._view, styles);

    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__)) {
      this._followPointer(subscribe, 'active', ACTIVE_EVENTS, onPointerActive);
    } else {
      if (subscribe) {
        this.on('touch', onWindowsActiveTouch);
        this.on('mouseLeave', onWindowsActiveLeave);
      } else {
        this.off('touch', onWindowsActiveTouch);
        this.off('mouseLeave', onWindowsActiveLeave);
        clearWindowsActive(this);
      }
      this._windowsListenActive(subscribe);
      // A button dims while held only when it has no :active style of its own.
      // @ts-ignore
      const view = this._view;
      if (view?.IsButton) view.DimsWhenPressed = !subscribe;
    }
  }

  private _followedStates: Set<string> | undefined;

  private _followPointer(subscribe: boolean, state: string, events: string[], handler: (args: any) => void) {
    const followed = (this._followedStates ??= new Set());
    if (subscribe === followed.has(state) || (subscribe && !this._followsStates())) return;
    if (subscribe) {
      followed.add(state);
      for (const event of events) this.addEventListener(event, handler, this);
    } else {
      followed.delete(state);
      for (const event of events) this.removeEventListener(event, handler, this);
      handler.call(this, { type: '' });
    }
  }

  private _windowsActiveListener: any;
  private _windowsActiveId = 0;

  // Inline elements a Text draws get no pointer events of their own; the Text reports their presses.
  private _windowsListenActive(on: boolean) {
    const view = (this as any)._view;
    if (!view || typeof masonEngine().AddEventListener !== 'function') return;
    if (on && !this._windowsActiveId) {
      const ref = new WeakRef(this);
      this._windowsActiveListener = masonDelegate('NativeScript.Mason.EventListener', (event: any) => {
        const owner: any = ref.deref();
        if (!owner) return;
        if (event.Data === '1') {
          for (const state of WINDOWS_ACTIVE_STATES) owner._addVisualState(state);
        } else {
          clearWindowsActive(owner);
        }
      });
      this._windowsActiveId = masonEngine().AddEventListener(view, 'mason:active', this._windowsActiveListener);
    } else if (!on && this._windowsActiveId) {
      masonEngine().RemoveEventListener(view, 'mason:active', this._windowsActiveId);
      this._windowsActiveId = 0;
      this._windowsActiveListener = undefined;
    }
  }

  @PseudoClassHandler('disabled')
  _disableHandler(subscribe: boolean) {
    const styles = compile(this);
    //@ts-ignore
    this._applyPseudoClassStyles('disabled', this._view, styles);
  }

  @PseudoClassHandler('focus')
  _focusHandler(subscribe: boolean) {
    this._watchFocus('focus', 'focus', 'blur', onWindowsFocus, onWindowsBlur, subscribe);
    this._syncFocusRing('focus', subscribe);
  }

  @PseudoClassHandler('focus-visible')
  _focusVisibleHandler(subscribe: boolean) {
    this._watchFocus('focus-visible', 'focus', 'blur', onWindowsFocusVisible, onWindowsFocusVisibleEnd, subscribe);
    this._syncFocusRing('focus-visible', subscribe);
  }

  @PseudoClassHandler('focus-within')
  _focusWithinHandler(subscribe: boolean) {
    this._watchFocus('focus-within', 'focusin', 'focusout', onWindowsFocusIn, onWindowsFocusOut, subscribe);
  }

  private _watchFocus(state: string, start: string, end: string, onStart: any, onEnd: any, subscribe: boolean) {
    //@ts-ignore
    this._applyPseudoClassStyles(state, this._view, compile(this));
    const followed = (this._followedStates ??= new Set());
    if (subscribe === followed.has(state) || (subscribe && !this._followsStates())) return;
    if (subscribe) {
      followed.add(state);
      this.on(start, onStart, this);
      this.on(end, onEnd, this);
    } else {
      followed.delete(state);
      this.off(start, onStart, this);
      this.off(end, onEnd, this);
      (this as any)._removeVisualState(state);
    }
  }

  private _focusStyles: Set<string> | undefined;

  // The default ring gives way to an element's own :focus or :focus-visible style.
  private _syncFocusRing(state: string, styled: boolean) {
    if (__ANDROID__) return;
    const styles = (this._focusStyles ??= new Set());
    if (styled) styles.add(state);
    else styles.delete(state);
    //@ts-ignore
    if (!this._view) return;
    //@ts-ignore
    if (__APPLE__) this._view.mason_setFocusRing?.(styles.size === 0);
    //@ts-ignore
    else masonEngine().SetFocusRing?.(this._view, styles.size === 0);
  }

  @PseudoClassHandler('blur')
  _blurHandler(subscribe: boolean) {
    const styles = compile(this);
    //@ts-ignore
    this._applyPseudoClassStyles('blur', this._view, styles);
  }

  forceStyleUpdate() {
    _forceStyleUpdate(this as any);
  }

  get _viewChildren() {
    return this._children.filter((child) => {
      return !child[isPlaceholder_] && child instanceof NSView;
    }) as NSView[];
  }

  public eachLayoutChild(callback: (child: NSView, isLast: boolean) => void): void {
    let lastChild: View = null;

    this.eachChildView((cv) => {
      cv._eachLayoutView((lv) => {
        if (lastChild && !lastChild.isCollapsed) {
          callback(lastChild, false);
        }

        lastChild = lv;
      });

      return true;
    });

    if (lastChild && !lastChild.isCollapsed) {
      callback(lastChild, true);
    }
  }

  // Core's lifecycle and cascade walks, which take in the generated elements.
  public eachChild(callback: (child: NSViewBase) => boolean) {
    if (this._before && callback(this._before) === false) return;
    if (this._eachViewChild(callback as never) && this._after) callback(this._after);
  }

  /** The `::before` and `::after` elements, once a rule may give them content. */
  _before: any;
  _after: any;

  /** False for replaced elements and controls, which generate no content. */
  get _hasGeneratedContent(): boolean {
    return true;
  }

  _addGenerated(slot: '_before' | '_after', element: any) {
    this[slot] = element;
    element[isTextChild_] = !!this[isText_];
    this._addView(element);
  }

  /** Puts a generated element into the native tree, or takes it out while it has no content. */
  _placeGenerated(element: any, shown: boolean) {
    if (!this._context || !element.nativeViewProtected || !!element._isAddedToNativeVisualTree === shown) return;
    this._masonSettleNativeAdds();
    if (shown) {
      element._isAddedToNativeVisualTree = this._addViewToNativeVisualTree(element, -1);
    } else {
      this._removeViewFromNativeVisualTree(element);
      element._isAddedToNativeVisualTree = false;
    }
    this.requestLayout();
  }

  /** Puts the generated elements back after native code replaced all the children. */
  _restoreGenerated() {
    for (const element of [this._before, this._after]) {
      if (!element?._isAddedToNativeVisualTree) continue;
      element._isAddedToNativeVisualTree = element._isMasonChild = false;
      this._placeGenerated(element, true);
    }
  }

  /** The native index after the last child, which is before a `::after`. */
  private _nativeEnd(): number {
    if (this._before?._isMasonChild || this._after?._isMasonChild) return this._nativeIndexFor(this._children.length);
    return __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? -1 : this._children.length;
  }

  private _nativeSlot(index: number): number {
    return this._before?._isMasonChild ? this._nativeIndexFor(index) : index;
  }

  // Live and allocation-free, like core's LayoutBase.eachChildView (walks run per view), and
  // likewise stopped by a callback that returns false.
  private _eachViewChild(callback: (child: NSView) => unknown): boolean {
    const children = this._children;
    for (let i = 0, length = children.length; i < length; i++) {
      const child = children[i];
      if (child && !child[isPlaceholder_] && child instanceof NSView) {
        if (callback(child) === false) return false;
      }
    }
    return true;
  }

  // Core's iOS requestLayout climbs to the Page and re-measures the whole tree in JS.
  // A Mason root's native compute already places every Mason descendant, so it skips
  // them and only runs core's layout for non-Mason views inside its subtree.

  /** True for a Mason view whose frame the Mason tree sets natively (iOS). */
  get _masonPlacedNatively(): boolean {
    return __APPLE__ && !!this[isMasonView_] && !!(this.parent as any)?.[isMasonView_];
  }

  /** Size a non-Mason child with core's measure: its native view rarely implements sizeThatFits. */
  _masonMeasureForeign(child: any): void {
    if (!__APPLE__ || child[isMasonView_] || !child.nativeViewProtected) return;
    // Text views (MasonText) have no `mason` of their own; their node does.
    const native = this.nativeViewProtected as any;
    const mason = native?.mason ?? native?.node?.mason;
    if (typeof mason?.setMeasureForViewBlock !== 'function') return;
    invalidateOnLayoutRequest(child, mason);
    const parentRef = new WeakRef(this);
    const childRef = new WeakRef(child);
    const spec = (known: number, available: number) => {
      if (!isNaN(known)) return Utils.layout.makeMeasureSpec(known, Utils.layout.EXACTLY);
      if (available > 0) return Utils.layout.makeMeasureSpec(available, Utils.layout.AT_MOST);
      return Utils.layout.makeMeasureSpec(0, Utils.layout.UNSPECIFIED);
    };
    mason.setMeasureForViewBlock(child.nativeViewProtected, (knownW: number, knownH: number, availW: number, availH: number) => {
      const parent = parentRef.deref();
      const view = childRef.deref();
      if (!parent || !view) return CGSizeMake(0, 0);
      NSView.measureChild(parent as never, view, spec(knownW, availW), spec(knownH, availH));
      return CGSizeMake(view.getMeasuredWidth(), view.getMeasuredHeight());
    });
  }

  /**
   * Sets a non-Mason child's percentage width/height (`null` clears it), resolved against the
   * containing block. Windows core calls this for every percentage; on Android and iOS a view calls
   * it when its native sizing can't express one. `false` when core should handle it.
   */
  _setChildPercentSize(child: any, horizontal: boolean, fraction: number | null): boolean {
    const nativeChild = child?.nativeViewProtected;
    if (!nativeChild || child[isMasonView_]) return false;
    const value = fraction ?? NaN;
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      if (horizontal) masonEngine().SetPercentWidth(nativeChild, value);
      else masonEngine().SetPercentHeight(nativeChild, value);
    } else if (__ANDROID__) {
      const mason = org.nativescript.mason.masonkit.Mason.getShared();
      if (horizontal) mason.setPercentWidth(nativeChild, value);
      else mason.setPercentHeight(nativeChild, value);
    } else if (__APPLE__) {
      if (horizontal) NSCMason.shared.setPercentWidth(nativeChild, value);
      else NSCMason.shared.setPercentHeight(nativeChild, value);
    } else {
      return false;
    }
    return true;
  }

  /**
   * A native removal relays out natively but runs no core layout pass, so `layoutChanged`
   * and non-Mason descendants miss it. Ask for one; an unloaded view is either being torn
   * down or on a covered page, so it asks if it loads again.
   */
  _masonRequestLayoutAfterRemoval(): void {
    if (!__APPLE__) return;
    if (this.isLoaded) this.requestLayout();
    else this._masonLayoutOnLoad = true;
  }
  private _masonLayoutOnLoad = false;

  /** Lay out the non-Mason views in this root's subtree from the frames Mason set. */
  _masonLayoutForeignDescendants(): void {
    if (!__APPLE__) return;
    const safeArea = (this as any).getSafeAreaInsets();
    const visit = (view: any) => {
      view.eachChildView((child: any) => {
        if (child[isMasonView_]) {
          if (!(child._masonLayoutWork > 0)) return true;
          // Keep `layoutChanged` working for the few views that listen to it.
          if (child.hasListeners?.(NSView.layoutChangedEvent)) {
            const b = child._getCurrentLayoutBounds();
            if (child._setCurrentLayoutBounds(b.left, b.top, b.right, b.bottom).boundsChanged) {
              child._raiseLayoutChangedEvent();
            }
          }
          visit(child);
        } else if (child.nativeViewProtected) {
          const b = child._getCurrentLayoutBounds();
          const w = Utils.layout.makeMeasureSpec(b.right - b.left, Utils.layout.EXACTLY);
          const h = Utils.layout.makeMeasureSpec(b.bottom - b.top, Utils.layout.EXACTLY);
          withRootSafeArea(child, safeArea, () => {
            NSView.measureChild(view, child, w, h);
            child.layout(b.left, b.top, b.right, b.bottom);
          });
        }
        return true;
      });
    };
    visit(this);
  }

  private _masonClimbRoot: any;
  private _masonClimbTurn: Set<any> | null = null;

  requestLayout(): void {
    // A natively placed view only needs its Mason root re-measured: skip the
    // per-ancestor hops (each a JS call plus a native setNeedsLayout).
    if (this._masonPlacedNatively) {
      // CSS asks once per layout property; reuse this turn's root while it is still flagged.
      if (climbedRoots && this._masonClimbTurn === climbedRoots && climbedThisTurn(this._masonClimbRoot)) return;
      let root: any = this.parent;
      while (root?.parent?.[isMasonView_]) root = root.parent;
      if (root && !climbedThisTurn(root)) root.requestLayout();
      this._masonClimbRoot = root;
      this._masonClimbTurn = climbedRoots;
      return;
    }
    // Core climbs on every call, once per changed property; once per turn is enough.
    if (__APPLE__ && climbedThisTurn(this)) return;
    super.requestLayout();
    if (__APPLE__) markClimbed(this);
  }

  _parentChanged(oldParent: any): void {
    climbedRoots?.delete(this);
    this._masonClimbTurn = null;
    super._parentChanged(oldParent);
  }

  getMeasuredWidth(): number {
    if (this._masonPlacedNatively && this.nativeViewProtected) {
      return Math.round(masonLayout.toDevicePixels(this.nativeViewProtected.frame.size.width));
    }
    return super.getMeasuredWidth();
  }

  getMeasuredHeight(): number {
    if (this._masonPlacedNatively && this.nativeViewProtected) {
      return Math.round(masonLayout.toDevicePixels(this.nativeViewProtected.frame.size.height));
    }
    return super.getMeasuredHeight();
  }

  public eachChildView(callback: (child: NSView) => boolean): void {
    this._eachViewChild(callback);
  }

  _addChildFromBuilder(name: string, value: any): void {
    this.addChild(value);
  }

  getChildrenCount() {
    let count = 0;
    this._eachViewChild(() => count++);
    return count;
  }

  get _childrenCount() {
    return this.getChildrenCount();
  }

  getChildAt(index: number) {
    let found: NSView;
    let i = 0;
    this._eachViewChild((child) => {
      if (i++ === index) found = child;
    });
    return found;
  }

  getChildIndex(child: unknown) {
    let index = -1;
    let i = 0;
    this._eachViewChild((c) => {
      if (c === child && index === -1) index = i;
      i++;
    });
    return index;
  }
  getChildById(id: string) {
    return getViewById(this as never, id);
  }

  addChild(child: any) {
    const edges = this._edgeChildren();
    this._masonAddChild(child);
    this._syncEdgeChildren(edges, child);
  }

  insertChild(child: any, atIndex: number) {
    const edges = this._edgeChildren();
    this._masonInsertChild(child, atIndex);
    this._syncEdgeChildren(edges, child);
  }

  replaceChild(child: any, atIndex: number) {
    const edges = this._edgeChildren();
    const replaced = this._children[atIndex];
    this._masonReplaceChild(child, atIndex);
    this._syncEdgeChildren(edges, child, replaced);
  }

  removeChild(child: any) {
    const edges = this._edgeChildren();
    this._masonRemoveChild(child);
    this._syncEdgeChildren(edges, child);
  }

  removeChildren() {
    const edges = this._edgeChildren();
    this._masonRemoveChildren();
    this._syncEdgeChildren(edges);
  }

  private _edgeChildren(): [any, any] {
    const children = this._children as any[];
    let first = 0;
    while (first < children.length && !hasPseudoClasses(children[first])) first++;
    let last = children.length - 1;
    while (last > first && !hasPseudoClasses(children[last])) last--;
    return [children[first], children[last]];
  }

  private _syncEdgeChildren([oldFirst, oldLast]: [any, any], ...touched: any[]) {
    const [first, last] = this._edgeChildren();
    for (const view of new Set([oldFirst, oldLast, first, last, ...touched])) {
      if (!hasPseudoClasses(view)) continue;
      setPseudoClass(view, 'first-child', view === first);
      setPseudoClass(view, 'last-child', view === last);
      setPseudoClass(view, 'only-child', view === first && view === last);
    }
  }

  private _masonAddChild(child: any) {
    if (!(child instanceof NSView)) this._masonSettleNativeAdds();
    if (child && child[isPlaceholder_] && child._view) {
      const after = !!this._after?._isMasonChild;
      if (__ANDROID__) {
        //@ts-ignore
        if (after) this._view.addChildAt(child._view, this._nativeEnd());
        //@ts-ignore
        else this._view.append(child._view);
      }

      if (__APPLE__) {
        //@ts-ignore
        if (after) this._view.mason_addChildAtElement(child._view, this._nativeEnd());
        //@ts-ignore
        else this._view.mason_append(child._view);
      }

      if (this[isText_]) {
        child[isTextChild_] = true;
      }

      this._children.push(child);

      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
        this._windowsAttachPlaceholder(child, -1);
      }
      return;
    }
    if (child instanceof NSView) {
      this._children.push(child);
      if (this[isText_]) {
        child[isTextChild_] = true;
      }
      this._addView(child);
    } else {
      if (text_ in child) {
        //@ts-ignore
        if (this._view) {
          if (__ANDROID__) {
            //@ts-ignore
            this._view.addChildAt(child[text_] || '', this._nativeEnd());
          }

          if (__APPLE__) {
            //@ts-ignore
            this._view.mason_addChildAtText(child[text_] || '', this._nativeEnd());
          }
        }
        this._children.push(child);
      } else if (child instanceof TextNode) {
        //@ts-ignore
        if (this._view) {
          if (__ANDROID__) {
            //@ts-ignore
            this._view.addChildAt(child[native_], this._nativeEnd());
          }

          if (__APPLE__) {
            //@ts-ignore
            this._view.mason_addChildAtNode(child[native_], this._nativeEnd());
          }
        }
        this._children.push(child);
      }
    }
  }

  insertBefore(child: any, reference: any) {
    if (reference === null || reference === undefined) {
      if (child && child.nodeType === 3) {
        this._updateTextNode(child, { type: 'add', index: -1, isBreak: child.nodeName === 'br' });
        return;
      }
      this.addChild(child);
      return;
    }
    let atIndex = this._children.indexOf(reference);
    if (atIndex === -1) {
      // reference may be a DOM text node; look it up via its native text-node back-link
      const nativeTextNode = reference[textNode_];
      if (nativeTextNode) {
        atIndex = (this._children as any[]).findIndex((c: any) => c && c[textNode_] === nativeTextNode);
      }
      if (atIndex === -1) {
        throw new Error('NotFoundError');
      }
    }

    if (child && child.nodeType === 3) {
      this._updateTextNode(child, { type: 'insert', index: atIndex, isBreak: child.nodeName === 'br' });
      return;
    }

    this.insertChild(child, atIndex);
  }

  // Native child index for an insertion at `atIndex`: counts only the
  // preceding siblings that already exist in the native tree. Text nodes and
  // placeholders attach natively right away, but NativeScript views attach
  // lazily (on `loaded`), so a raw `_children` index can run ahead of the
  // native children list and push the insert past the end.
  private _nativeIndexFor(atIndex: number) {
    let index = this._before?._isMasonChild ? 1 : 0;
    const max = Math.min(atIndex, this._children.length);
    for (let i = 0; i < max; i++) {
      const c: any = this._children[i];
      if (!c) {
        continue;
      }
      if (c instanceof ProxyViewContainer) {
        index += c._getNativeViewsCount();
        continue;
      }
      if (c[textNode_] || c instanceof TextNode || text_ in c || (c[isPlaceholder_] && c[native_]) || c._isMasonChild) {
        index++;
      }
    }
    return index;
  }

  private _attachCursor: { child: any; jsIndex: number; nativeIndex: number } | undefined;

  private _hoistingProxy(child: any): any {
    let proxy;
    let p = child?.parent;
    while (p instanceof ProxyViewContainer) {
      proxy = p;
      p = p.parent;
    }
    return p === this ? proxy : undefined;
  }

  _nativeAttachIndex(child: any, atIndex: number): { jsIndex: number; nativeIndex: number } {
    if (child[generated_]) {
      this._attachCursor = undefined;
      const at = child === this._before ? 0 : this._children.length;
      return { jsIndex: at, nativeIndex: child === this._before ? 0 : this._nativeIndexFor(at) };
    }
    const proxy = this._hoistingProxy(child);
    if (proxy) {
      // Core offsets a passthrough host's children by the host's own slot only under a
      // LayoutBase, so `atIndex` is the child's native index inside the host.
      this._attachCursor = undefined;
      const jsIndex = this._children.indexOf(proxy);
      const inside = atIndex >= 0 ? atIndex : proxy._getNativeViewsCount();
      return { jsIndex, nativeIndex: jsIndex <= -1 ? -1 : this._nativeIndexFor(jsIndex) + inside };
    }
    const cur = this._attachCursor;
    let jsIndex: number;
    let nativeIndex: number;
    if (atIndex <= -1 && cur && this._children[cur.jsIndex] === cur.child && this._children[cur.jsIndex + 1] === child) {
      jsIndex = cur.jsIndex + 1;
      nativeIndex = cur.nativeIndex + 1;
    } else {
      jsIndex = atIndex <= -1 ? this._children.indexOf(child) : atIndex;
      nativeIndex = jsIndex <= -1 ? jsIndex : this._nativeIndexFor(jsIndex);
    }
    this._attachCursor = jsIndex >= 0 && nativeIndex >= 0 ? { child, jsIndex, nativeIndex } : undefined;
    return { jsIndex, nativeIndex };
  }

  _invalidateAttachCursor() {
    this._attachCursor = undefined;
  }

  /** Runs an iOS View's queued inserts before a native child edit. */
  private _masonSettleNativeAdds() {
    if ((this as any)._masonPendingAdds) (this as any)._masonFlushNativeAdds();
  }

  // Windows attaches element children on load with no index, after text runs that attached
  // straight away, so an append would land them after text that comes later.
  _windowsNativeIndexOf(child: any, atIndex: number): number {
    if (child[generated_] || this._hoistingProxy(child)) return this._nativeAttachIndex(child, atIndex).nativeIndex;
    if (atIndex >= 0) return atIndex;
    const slot = this._children.indexOf(child);
    return slot >= 0 ? this._nativeIndexFor(slot) : atIndex;
  }

  _childIndexToNativeChildIndex(index?: number): number {
    if ((__WINDOWS__ || __LINUX__ || __HARMONYOS__) && typeof index === 'number' && index >= 0) {
      return this._nativeIndexFor(index);
    }
    return super._childIndexToNativeChildIndex(index);
  }

  private _masonInsertChild(child: any, atIndex: number) {
    this._masonSettleNativeAdds();
    this._invalidateAttachCursor();
    if (child && child[isPlaceholder_] && child._view) {
      const nativeIndex = this._nativeIndexFor(atIndex);
      this._children.splice(atIndex, 0, child);
      if (this[isText_]) {
        child[isTextChild_] = true;
      }

      if (__ANDROID__) {
        //@ts-ignore
        this._view.addChildAt(child._view, nativeIndex);
      }

      if (__APPLE__) {
        //@ts-ignore
        this._view.mason_addChildAtElement(child._view, nativeIndex);
      }

      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
        this._windowsAttachPlaceholder(child, nativeIndex);
      }
    } else if (child instanceof NSView) {
      this._children.splice(atIndex, 0, child);
      if (this[isText_]) {
        child[isTextChild_] = true;
      }
      this._addView(child, atIndex);
    }
  }

  private _masonReplaceChild(child: any, atIndex: number) {
    this._masonSettleNativeAdds();
    this._invalidateAttachCursor();
    if (child && child[isPlaceholder_] && child._view) {
      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) this._windowsRemoveSlot(atIndex);
      this._children[atIndex] = child;
      if (this[isText_]) {
        child[isTextChild_] = true;
      }

      if (__ANDROID__) {
        //@ts-ignore
        this._view.replaceChildAt(child._view, this._nativeSlot(atIndex));
      }

      if (__APPLE__) {
        //@ts-ignore
        this._view.mason_replaceChildAtElement(child._view, this._nativeSlot(atIndex));
      }

      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
        this._windowsAttachPlaceholder(child, atIndex);
      }
    } else if (child instanceof NSView) {
      this._children[atIndex] = child;
      if (this[isText_]) {
        child[isTextChild_] = true;
      }
      this._addView(child, atIndex);
    } else {
      if (text_ in child) {
        //@ts-ignore
        if (this._view) {
          if (__ANDROID__) {
            //@ts-ignore
            this._view.replaceChildAt(child[text_] || '', this._nativeSlot(atIndex));
          }

          if (__APPLE__) {
            //@ts-ignore
            this._view.mason_replaceChildAtText(child[text_] || '', this._nativeSlot(atIndex));
          }
        }
        if (this._children.length >= atIndex) {
          this._children[atIndex] = { text: child[text_] || '' };
        } else {
          this._children.push({ text: child[text_] || '' });
        }
      }
    }
  }

  private _masonRemoveChild(child: any) {
    this._masonSettleNativeAdds();
    this._invalidateAttachCursor();
    // A placeholder (e.g. Br) was never `_addView`-ed, so remove its native node directly.
    if (child && child[isPlaceholder_] && child._view) {
      const index = this._children.indexOf(child);
      if (index > -1) {
        this._children.splice(index, 1);
        if (__ANDROID__) {
          //@ts-ignore
          this._view.removeChild(child._view.node);
        }
        if (__APPLE__) {
          //@ts-ignore
          this._view.mason_removeChildNode(child._view.node);
        }
        if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
          this._windowsRemoveContent(child._view);
        }
        child[isTextChild_] = false;
        (this as any).requestLayout?.();
      }
      return;
    }
    // Framework text node: it isn't stored in `_children` directly — its native
    // `MasonTextNode` is stamped on it as `child[textNode_]`. Use that to locate
    // and remove the matching native node from the mason tree. NativeScript has
    // no real text nodes (frameworks just set `.text`), so this is what lets a
    // framework's `removeChild(textNode)` actually drop the mason node.
    if (child && child[textNode_]) {
      const native = child[textNode_];
      const tnIndex = this._children.findIndex((c: any) => c && c[textNode_] === native);
      if (tnIndex > -1) {
        this._nativeRemoveChildNode(native, tnIndex);
        this._children.splice(tnIndex, 1);
        // Drop the proxy binding so a later re-adopt re-installs cleanly.
        child[textNodeProxied_] = false;
        child[textNode_] = undefined;
        (this as any).requestLayout?.();
        return;
      }
    }

    const index = this._children.indexOf(child);
    if (index > -1) {
      this._children.splice(index, 1);
      this._removeView(child);
    }
  }

  // By node when the native build supports it, else by index.
  private _nativeRemoveChildNode(node: any, index: number) {
    this._masonSettleNativeAdds();
    //@ts-ignore
    const view = this._view;
    if (!view) return;
    if (__ANDROID__) {
      //@ts-ignore
      if (node && typeof view.removeChild === 'function') view.removeChild(node);
      //@ts-ignore
      else view.removeChildAt(index);
    }
    if (__APPLE__) {
      //@ts-ignore
      if (node && view.mason_removeChildNode) view.mason_removeChildNode(node);
      //@ts-ignore
      else view.mason_removeChildAt?.(index);
    }
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) this._windowsRemoveContent(node);
  }

  private _windowsAttachPlaceholder(child: any, index: number) {
    const slot = this._children.indexOf(child);
    this._windowsInsertContent(child._view, slot > -1 ? this._nativeIndexFor(slot) : index);
  }

  // Children go over in author order; the native container groups the inline ones into lines.
  private _windowsInsertContent(item: any, index: number) {
    const view = (this as any)._view;
    if (!view || !item) return;
    masonEngine().InsertContent(view, item, index);
    queueContentFlush();
  }

  private _windowsRemoveContent(item: any) {
    const view = (this as any)._view;
    if (!view || !item) return;
    masonEngine().RemoveContent(view, item);
    queueContentFlush();
  }

  private _windowsRemoveSlot(slot: number) {
    const old: any = this._children[slot];
    if (old) this._windowsRemoveContent(old[textNode_] ?? windowsNativeOf(old));
  }

  private _masonRemoveChildren() {
    const children = this._children as any[];
    if (children.length === 0) {
      return;
    }
    this._masonSettleNativeAdds();
    // Backwards, so index-based native removal stays aligned. Text runs and
    // placeholders hold native nodes too.
    for (let i = children.length - 1; i >= 0; i--) {
      const child = children[i];
      if (!child) continue;
      if (child[isPlaceholder_]) {
        if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__) && child._view) this._nativeRemoveChildNode(child._view.node, i);
        child[isTextChild_] = false;
      } else if (child instanceof NSView) {
        // @ts-ignore
        child._isMasonChild = false;
        this._removeView(child);
      } else if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__) && text_ in child) {
        const node = child[textNode_];
        this._nativeRemoveChildNode(node, i);
        // Unbind the framework node so it can be adopted again.
        const raw = node?.__raw__;
        if (raw) {
          raw[textNodeProxied_] = false;
          raw[textNode_] = undefined;
        }
      }
    }
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) masonEngine().ClearContent((this as any)._view);
    children.splice(0);
    this._invalidateAttachCursor();
    this.requestLayout();
  }

  [zIndexProperty.getDefault]() {
    return undefined;
  }

  [zIndexProperty.setNative](value: number) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.zIndex = value;
    }
  }

  [directionProperty.setNative](value: CoreTypes.LayoutDirectionType) {
    // @ts-ignore
    super[directionProperty.setNative]?.(value);
    const style = (this as any)._styleHelper;
    if (style) {
      style.direction = value === 'rtl' || value === 'ltr' ? value : 'inherit';
      (this as any)[remapLogicalBoxes_](false);
    }
  }

  set verticalAlign(value) {
    this.style.verticalAlign = value;
  }

  get verticalAlign() {
    return this.style.verticalAlign;
  }

  [verticalAlignProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.verticalAlign = value;
    }
  }

  // @ts-ignore
  set flex(value) {
    this.style.flex = value;
  }

  get flex() {
    return this.style.flex;
  }

  set textWrap(value) {
    this.style.textWrap = value;
  }

  get textWrap() {
    return this.style.textWrap;
  }

  [textWrapProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.textWrap = value;
    }
  }

  set aspectRatio(value: number) {
    this.style.aspectRatio = value;
  }

  get aspectRatio() {
    return this.style.aspectRatio;
  }

  [aspectRatioProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.aspectRatio = value;
    }
  }

  // -- Platform bridge methods for native text node operations --

  private _createOrUpdateNativeTextNode(node: any, text: string): any {
    // Frameworks may hand over raw values (Svelte's `{n}` makes a text node from a number).
    text = text == null ? '' : String(text);
    if (node[textNode_]) {
      if (__ANDROID__) {
        (node[textNode_] as org.nativescript.mason.masonkit.TextNode).setData(text);
      }
      if (__APPLE__) {
        (node[textNode_] as MasonTextNode).data = text;
      }
      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
        (node[textNode_] as NativeScript.Mason.TextNode).Data = text;
      }
      this._installTextNodeProxy(node);
      return node[textNode_];
    }

    let textNode;
    if (__ANDROID__) {
      textNode = new org.nativescript.mason.masonkit.TextNode(Tree.instance.native as never, text);
    }
    if (__APPLE__) {
      textNode = MasonTextNode.alloc().initWithMasonDataAttributes(Tree.instance.native as never, text, null);
    }
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      const tn = new NativeScript.Mason.TextNode();
      tn.Data = text;
      textNode = tn;
    }
    node[textNode_] = textNode;
    // Back-reference from the native node to the framework text node.
    textNode['__raw__'] = node;
    this._installTextNodeProxy(node);
    return textNode;
  }

  /**
   * Bind a framework text node directly to its backing native `MasonTextNode`.
   *
   * Once mason adopts a text node (any framework — dominative/undom, Vue, React,
   * Angular) we redefine its `data` accessor so future in-place writes
   * (`node.data = …`, `node.nodeValue = …`, `node.textContent = …`, all of which
   * funnel through `data` on a CharacterData node) flow straight through to the
   * native node and trigger a relayout. The original accessor is still invoked so
   * the framework's own bookkeeping (undom's `__undom_data`, change callbacks)
   * stays intact. This is the framework-agnostic counterpart to the structural
   * reconcile in `textProperty.setNative` — structure is handled there, granular
   * text edits are handled here, with no per-framework glue.
   */
  private _installTextNodeProxy(node: any) {
    if (!node || node[textNodeProxied_]) return;

    // Locate the inherited `data` accessor (undom CharacterData and friends define
    // it on a prototype). If the node isn't CharacterData-like there's nothing to
    // proxy — the structural path already covers it.
    let proto = Object.getPrototypeOf(node);
    let dataDesc: PropertyDescriptor | undefined;
    while (proto && !dataDesc) {
      dataDesc = Object.getOwnPropertyDescriptor(proto, 'data');
      proto = Object.getPrototypeOf(proto);
    }
    if (!dataDesc || !dataDesc.set) return;

    node[textNodeProxied_] = true;
    const owner = this;

    Object.defineProperty(node, 'data', {
      configurable: true,
      enumerable: false,
      get() {
        return dataDesc.get ? dataDesc.get.call(this) : this.__undom_data;
      },
      set(value: any) {
        // Preserve the framework's own bookkeeping first.
        dataDesc.set.call(this, value);

        // Push through to the native node (read `textNode_` lazily so we always
        // target the current backing node even if it was re-created).
        const nativeTextNode = this[textNode_];
        if (nativeTextNode) {
          const data = value == null ? '' : `${value}`;
          if (__ANDROID__) (nativeTextNode as org.nativescript.mason.masonkit.TextNode).setData(data);
          if (__APPLE__) (nativeTextNode as MasonTextNode).data = data;
          if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) (nativeTextNode as NativeScript.Mason.TextNode).Data = data;
          // Re-measure/layout so the new text is reflected on screen.
          (owner as any).requestLayout?.();
        }
      },
    });
  }

  private _nativeAddChild(textNode: any, index: number) {
    this._masonSettleNativeAdds();
    //@ts-ignore
    if (__ANDROID__) this._view.addChildAt(textNode, index);
    //@ts-ignore
    if (__APPLE__) this._view.mason_addChildAtNode(textNode, index);
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) this._windowsInsertContent(textNode, index);
  }

  private _nativeReplaceChild(textNode: any, index: number) {
    this._masonSettleNativeAdds();
    //@ts-ignore
    if (__ANDROID__) this._view.replaceChildAt(textNode, this._nativeSlot(index));
    //@ts-ignore
    if (__APPLE__) this._view.mason_replaceChildAtNode(textNode, this._nativeSlot(index));
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      this._windowsRemoveSlot(index);
      this._windowsInsertContent(textNode, this._nativeIndexFor(index));
    }
  }

  private _setOrPushChild(index: number, entry: any) {
    if (this._children.length > index) {
      //@ts-ignore
      this._children[index] = entry;
    } else {
      //@ts-ignore
      this._children.push(entry);
    }
  }

  // Splices a text-node entry in at `index`, shifting existing children right.
  private _spliceOrPushChild(index: number, entry: any) {
    if (this._children.length > index) {
      //@ts-ignore
      this._children.splice(index, 0, entry);
    } else {
      //@ts-ignore
      this._children.push(entry);
    }
  }

  // -- Unified text node update (cross-platform) --

  private _updateTextNode(
    node: any,
    operation: {
      type: 'add' | 'replace' | 'insert';
      index?: number;
      isBreak?: boolean;
    } | null = null,
    textOverride?: string,
  ) {
    this._invalidateAttachCursor();
    const text = textOverride !== undefined ? textOverride : String(node.text ?? node.data ?? '');
    const textNode = this._createOrUpdateNativeTextNode(node, text);

    if (!operation) return;

    // Native runs start as text; an in-place update keeps the run's kind.
    if ((__WINDOWS__ || __LINUX__ || __HARMONYOS__) && textNode && !!operation.isBreak !== !!textNode.__masonBreak) {
      textNode.SetBreak(!!operation.isBreak);
      textNode.__masonBreak = !!operation.isBreak;
    }

    const entry = { [text_]: text, [textNode_]: textNode, [textNodeIndex_]: operation.index ?? this._children.length };

    switch (operation.type) {
      case 'add':
        this._nativeAddChild(textNode, this._nativeEnd());
        //@ts-ignore
        this._children.push({ ...entry, [textNodeIndex_]: this._children.length });
        break;
      case 'replace':
        if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__) || (this._children[operation.index] as any)?.[textNode_] !== textNode) this._nativeReplaceChild(textNode, operation.index);
        this._setOrPushChild(operation.index, entry);
        break;
      case 'insert': {
        // `operation.index` is a `_children` slot; the native child list can
        // lag behind it (elements attach lazily on `loaded`), so map it the
        // same way `insertChild` does or the run lands past the end.
        const index = Math.max(0, Math.min(operation.index ?? this._children.length, this._children.length));
        this._nativeAddChild(textNode, this._nativeIndexFor(index));
        this._spliceOrPushChild(index, entry);
        break;
      }
    }
  }

  _onCssStateChange() {
    super._onCssStateChange();
    this._reportCssState();
  }

  /** Names what the matched rules set that nothing reads; only while CSS diagnostics are on. */
  private _reportCssState() {
    if (!cssDiagnosticsEnabled()) return;
    reportUnknownProperties(this as never, Object.entries((this as any)._cssState?._appliedPropertyValues ?? {}));
  }

  onResumeNativeUpdates() {
    super.onResumeNativeUpdates();
    flushTransitions(this.style);
  }

  onUnloaded() {
    transitionsUnloaded(this.style);
    super.onUnloaded();
  }

  onLoaded() {
    super.onLoaded();
    transitionsLoaded(this.style);
    this._reportCssState();
    if (this._masonLayoutOnLoad) {
      this._masonLayoutOnLoad = false;
      this.requestLayout();
    }
  }

  // The text size factor in use here; 1 unless the user picked another size and the app follows it.
  _textScale = 1;

  /** iOS: text follows the user's text size where core's own opt-in says so. Android always does. */
  _syncTextScale() {
    if (!__APPLE__) return;
    const style: any = this.style;
    let scale = 1;
    if (style.iosAccessibilityAdjustsFontSize) {
      scale = Math.max(style.fontScaleInternal, style.iosAccessibilityMinFontScale || 0);
      if (style.iosAccessibilityMaxFontScale) scale = Math.min(scale, style.iosAccessibilityMaxFontScale);
    }
    this._textScale = scale;
    const inherited = (this.parent as any)?._textScale;
    // 0 takes the parent's, which reaches the native children too.
    (this as any)._view?.mason_setTextScale?.(scale === (inherited ?? 1) ? 0 : scale);
  }

  [fontScaleInternalProperty.setNative](_value: number) {
    this._syncTextScale();
  }

  [iosAccessibilityAdjustsFontSizeProperty.setNative](_value: boolean) {
    this._syncTextScale();
  }

  [iosAccessibilityMinFontScaleProperty.setNative](_value: number) {
    this._syncTextScale();
  }

  [iosAccessibilityMaxFontScaleProperty.setNative](_value: number) {
    this._syncTextScale();
  }

  [fontInternalProperty.setNative](value: any) {
    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__)) return;
    masonEngine().SetContentFont((this as any)._view, windowsFontSource(value));
  }

  // -- Text setter: framework adapter driven --

  [textProperty.setNative](value: string) {
    const adapter = frameworkRegistry.find(this);
    if (adapter) {
      const frameworkEl = frameworkRegistry.getElement(this);
      const nodes = frameworkEl ? adapter.getChildren(frameworkEl) : [];

      if (nodes.length === 0) {
        // DOM-shim frameworks with no framework-tracked child (e.g. a Label-like
        // element with plain `.text` set directly) need a stable synthetic node
        // to key the reuse cache on. Without it every write falls through to the
        // "always new" replace path and orphans native TextNodes.
        if (adapter.syntheticTextOnEmpty) {
          let node = (this as any)[emptyTextNode_];
          if (!node) {
            node = {};
            (this as any)[emptyTextNode_] = node;
          }
          node.text = value;
          this._updateTextNode(node, { type: this._children.length === 0 ? 'add' : 'replace', index: 0, isBreak: false });
          return;
        }
        for (let i = this._children.length - 1; i >= 0; i--) {
          const child = this._children[i] as any;
          if (child?.[textNode_]?.['__raw__']) {
            this._nativeRemoveChildNode(child[textNode_], i);
            this._children.splice(i, 1);
          }
        }
      } else {
        reconcileTextRuns(this as any, nodes, (n) => adapter.classify(n), this._textRunTrimOptions());
        return;
      }
    }

    // Fallback: direct textContent
    if ('textContent' in this) {
      // @ts-ignore
      this.textContent = value;
    }
  }

  [textContentProperty.setNative](value: string) {
    const text = value == null ? '' : String(value);
    const existing = (this as any)[emptyTextNode_];
    if (text !== '' && existing && this._children.length === 1 && (this._children[0] as any)?.[textNode_]?.['__raw__'] === existing) {
      existing.text = text;
      this._updateTextNode(existing, null);
      this.requestLayout();
      return;
    }

    if (this._children.length > 0) {
      this._masonRemoveChildren();
    }

    if (text === '') {
      return;
    }

    let node = (this as any)[emptyTextNode_];
    if (!node) {
      node = {};
      (this as any)[emptyTextNode_] = node;
    }
    node.text = text;
    this._updateTextNode(node, { type: 'add', index: 0, isBreak: false });
  }

  private _textRunTrimOptions(): TextRunReconcileOptions {
    let cur: any = this;
    while (cur) {
      const ws = cur.style?.whiteSpace;
      if (ws === 'pre' || ws === 'pre-wrap' || ws === 'break-spaces') {
        return TRIM_NONE;
      }
      if (ws === 'normal' || ws === 'nowrap' || ws === 'pre-line') {
        break;
      }
      if (cur.cssType === 'pre') {
        return TRIM_NONE;
      }
      cur = cur.parent;
    }

    const display = (this as any).style?.display;
    const isInline = display === 'inline' || (display == null && this instanceof TextBase && !(this instanceof ButtonBase) && !BLOCK_TEXT_TAGS.has((this as any).cssType));
    if (isInline) {
      const parent: any = this.parent;
      if (parent && !BLOCKIFYING_DISPLAYS.has(parent.style?.display)) {
        const siblings = parent._children;
        if (Array.isArray(siblings)) {
          const idx = siblings.indexOf(this);
          if (idx > -1) {
            const trimLeading = idx === 0;
            const trimTrailing = idx === siblings.length - 1;
            if (trimLeading && trimTrailing) return TRIM_BOTH;
            if (!trimLeading && !trimTrailing) return TRIM_NONE;
            return { trimLeading, trimTrailing };
          }
        }
      }
    }

    return TRIM_BOTH;
  }

  get filter() {
    return this.style.filter;
  }

  set filter(value: string) {
    this.style.filter = value;
  }

  [filterProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.filter = value;
    }
  }

  // @ts-ignore
  set borderRadius(value) {
    this.style.borderRadius = value;
  }

  get borderRadius() {
    return this.style.borderRadius;
  }

  [borderRadiusProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.borderRadius = value;
      (this as any)[borderRadiusCorners_] = undefined;
    }
  }

  [borderRadiusProperty.getDefault]() {
    // @ts-ignore
    return this._styleHelper?.borderRadius;
  }

  // `border-radius` / `border-color` arriving as core's longhands.

  private _nativeBorderRadiusCorners(): CornerRadius[] {
    // @ts-ignore
    const style = this._styleHelper as MasonStyle | undefined;
    if (style && !style.hasBorderRadius()) {
      return borderRadiusCorners('0');
    }
    const native = String(style?.borderRadius ?? '').trim();
    try {
      return borderRadiusCorners(native || '0');
    } catch {
      return borderRadiusCorners('0');
    }
  }

  private _borderRadiusCorner(corner: CornerIndex, value: CoreTypes.LengthType) {
    // @ts-ignore
    const style = this._styleHelper;
    if (!style) {
      return;
    }
    const cornerCss = isCssLength(value) ? value.css : typeof value === 'string' ? value : undefined;
    if (cornerCss !== undefined ? (style as MasonStyle)._writeCornerCss(corner, cornerCss) : (style as MasonStyle)._writeCornerLength(corner, value)) {
      (this as any)[borderRadiusCorners_] = undefined;
      return;
    }
    let corners: CornerRadius[] = (this as any)[borderRadiusCorners_];
    if (!corners) {
      corners = (this as any)[borderRadiusCorners_] = this._nativeBorderRadiusCorners();
    }
    // Resolve math functions first: the corner parser can't read them.
    const text = lengthToCssString(masonLength(value));
    const css = resolveCssMathIn(text, (style as MasonStyle).emBasisFor(text));
    const radius = (corners[corner] = /\s/.test(css) ? parseCornerRadius(css) : [css, css]);
    const shorthand = composeBorderRadius(corners);
    if ((style as MasonStyle)._writeCornerRadius(corner, radius, shorthand)) {
      return;
    }
    // @ts-ignore
    style.borderRadius = shorthand;
  }

  private _nativeCornerRadius(corner: CornerIndex): string {
    // @ts-ignore
    const style = this._styleHelper as MasonStyle | undefined;
    if (style?._cornerRadiusIsZero(corner)) {
      return '0';
    }
    const [h, v] = this._nativeBorderRadiusCorners()[corner];
    return h === v ? h : `${h} ${v}`;
  }

  [borderTopLeftRadiusProperty.getDefault]() {
    return this._nativeCornerRadius(0);
  }

  [borderTopRightRadiusProperty.getDefault]() {
    return this._nativeCornerRadius(1);
  }

  [borderBottomRightRadiusProperty.getDefault]() {
    return this._nativeCornerRadius(2);
  }

  [borderBottomLeftRadiusProperty.getDefault]() {
    return this._nativeCornerRadius(3);
  }

  [borderTopLeftRadiusProperty.setNative](value: CoreTypes.LengthType) {
    this._borderRadiusCorner(0, value);
  }

  [borderTopRightRadiusProperty.setNative](value: CoreTypes.LengthType) {
    this._borderRadiusCorner(1, value);
  }

  [borderBottomRightRadiusProperty.setNative](value: CoreTypes.LengthType) {
    this._borderRadiusCorner(2, value);
  }

  [borderBottomLeftRadiusProperty.setNative](value: CoreTypes.LengthType) {
    this._borderRadiusCorner(3, value);
  }

  [borderTopColorProperty.setNative](value: any) {
    (this as any)._styleHelper?.setBorderSideColor('top', value);
  }

  [borderRightColorProperty.setNative](value: any) {
    (this as any)._styleHelper?.setBorderSideColor('right', value);
  }

  [borderBottomColorProperty.setNative](value: any) {
    (this as any)._styleHelper?.setBorderSideColor('bottom', value);
  }

  [borderLeftColorProperty.setNative](value: any) {
    (this as any)._styleHelper?.setBorderSideColor('left', value);
  }

  set border(value) {
    this.style.border = value;
  }

  get border() {
    return this.style.border;
  }

  // @ts-ignore
  set background(value) {
    this.style.background = value;
  }

  get background() {
    return this.style.background;
  }

  [backgroundProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.background = value;
    }
  }

  [backgroundColorProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // Pass the raw value straight through — the style setter's normalizeColorValue handles
      // number / string / Color / {argb} via duck-typing, which is robust even when a `Color`
      // instance comes from a different @nativescript/core copy (cross-copy `instanceof` fails).
      // @ts-ignore
      style.backgroundColor = value;
      return;
      // eslint-disable-next-line no-unreachable
      switch (typeof value) {
        case 'number':
          // @ts-ignore
          style.backgroundColor = value;
          return;
        case 'object':
          if (value instanceof Color) {
            // @ts-ignore
            style.backgroundColor = value.argb;
            return;
          }
          break;
        case 'string':
          try {
            const color = new Color(value);
            // @ts-ignore
            style.backgroundColor = color.argb;
          } catch (error) {}
          return;
      }
    }
  }

  [borderLeftWidthProperty.setNative](value: CoreTypes.LengthType) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.borderLeftWidth = masonLength(value);
    }
  }

  [borderTopWidthProperty.setNative](value: CoreTypes.LengthType) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.borderTopWidth = masonLength(value);
    }
  }

  [borderRightWidthProperty.setNative](value: CoreTypes.LengthType) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.borderRightWidth = masonLength(value);
    }
  }

  [borderBottomWidthProperty.setNative](value: CoreTypes.LengthType) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.borderBottomWidth = masonLength(value);
    }
  }

  [lineHeightProperty.setNative](value: CoreTypes.LengthType) {
    // @ts-ignore
    const style = this._styleHelper;
    // @ts-ignore
    if (style) style.lineHeight = masonRawDeclaration(this.style, 'lineHeight', value);
  }

  [letterSpacingProperty.setNative](value: CoreTypes.LengthType) {
    // @ts-ignore
    const style = this._styleHelper;
    // @ts-ignore
    if (style) style.letterSpacing = masonRawDeclaration(this.style, 'letterSpacing', value);
  }

  [textAlignmentProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    // @ts-ignore
    if (style) style.textAlignment = value;
  }

  [textDecorationProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.textDecoration = String(value);
      // The shorthand resets every longhand natively, but core tracks each as its own
      // property and won't reapply one it already holds. Put the explicit ones back.
      const cssStyle = this.style as any;
      for (const name of ['textDecorationLine', 'textDecorationStyle', 'textDecorationColor', 'textDecorationThickness']) {
        const longhand = cssStyle[name];
        if (longhand !== undefined && longhand !== null && longhand !== '') {
          style[name] = longhand;
        }
      }
    }
  }

  // @ts-ignore
  [borderColorProperty.setNative](value: any) {
    if (__ANDROID__) {
      const s = (this as any)._styleHelper as MasonStyle | undefined;
      if (s) s.setBorderColor(String(value));
      // @ts-ignore
      else nodeHelper().setBorderColor(this.nativeView, String(value));
    } else if (__APPLE__) {
      const s = (this as any)._styleHelper as MasonStyle | undefined;
      if (s) s.setBorderColor(String(value));
      // @ts-ignore
      else (this.nativeView as any).style.setBorderColor(String(value));
    } else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      // @ts-ignore
      const style = this._styleHelper;
      // @ts-ignore
      if (style) style.setBorderColor(String(value));
    }
  }

  // `border-style`, `border` and `border-<side>` are shorthands over these.
  [borderTopStyleProperty.setNative](value: any) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) style.borderTopStyle = String(value ?? 'none');
  }

  [borderRightStyleProperty.setNative](value: any) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) style.borderRightStyle = String(value ?? 'none');
  }

  [borderBottomStyleProperty.setNative](value: any) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) style.borderBottomStyle = String(value ?? 'none');
  }

  [borderLeftStyleProperty.setNative](value: any) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) style.borderLeftStyle = String(value ?? 'none');
  }

  // @ts-ignore
  [backgroundImageProperty.setNative](value: any) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.backgroundImage = backgroundImageToCssString(value);
    }
  }

  // @ts-ignore
  [listStyleTypeProperty.setNative](value: any) {
    if (__ANDROID__) {
      // @ts-ignore
      nodeHelper().setListStyleType(this.nativeView, String(value));
    } else if (__APPLE__) {
      // @ts-ignore
      (this.nativeView as any).style.applyListStyleType(String(value));
    } else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      const style = (this as any)._styleHelper;
      if (style) style.listStyleType = String(value).trim().toLowerCase() as ListStyleType;
    }
  }

  // @ts-ignore
  [listStylePositionProperty.setNative](value: any) {
    if (__ANDROID__) {
      // @ts-ignore
      nodeHelper().setListStylePosition(this.nativeView, String(value));
    } else if (__APPLE__) {
      // @ts-ignore
      (this.nativeView as any).style.applyListStylePosition(String(value));
    } else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      const style = (this as any)._styleHelper;
      const position = String(value).trim().toLowerCase();
      if (style && (position === 'inside' || position === 'outside')) style.listStylePosition = position;
    }
  }

  get boxSizing(): BoxSizing {
    return this.style.boxSizing;
  }

  set boxSizing(value: BoxSizing) {
    this.style.boxSizing = value;
  }

  [boxSizingProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.boxSizing = value;
    }
  }

  get display() {
    return this.style.display;
  }

  set display(value: Display) {
    this.style.display = value;
  }

  [visibilityProperty.setNative](value) {
    super[visibilityProperty.setNative]?.(value);
    // @ts-ignore
    const style = this._styleHelper;
    if (style) style.visibility = value;
  }

  [displayProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    // Text draws in its own element: without a box it lays out as inline.
    if (style) applyDisplay(style, value === 'contents' && this instanceof TextBase ? 'inline' : value);
  }

  get overflow() {
    return this.style.overflow;
  }

  set overflow(value) {
    this.style.overflow = value;
  }

  get overflowX() {
    return this.style.overflowX;
  }

  set overflowX(value: Overflow) {
    this.style.overflowX = value;
  }

  [overflowXProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.overflowX = value;
    }
  }

  get overflowY() {
    return this.style.overflowY;
  }

  set overflowY(value: Overflow) {
    this.style.overflowY = value;
  }

  [overflowYProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.overflowY = value;
    }
  }

  get scrollBarWidth() {
    return this.style.scrollBarWidth;
  }

  set scrollBarWidth(value: Length) {
    this.style.scrollBarWidth = value;
  }

  [scrollBarWidthProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.scrollBarWidth = value;
    }
  }

  get position() {
    return this.style.position;
  }

  set position(value: Position) {
    this.style.position = value;
  }

  [positionProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.position = value;
    }
  }

  // Font props only land in the style buffer, which the TextBlock-backed text doesn't read, so they
  // must be forwarded to the native Text control to take visual effect. No-op off a Text container.
  private _applyTextRunProp(method: string, arg: number) {
    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__)) return;
    try {
      const view = (this as any)._view;
      if (view && typeof view[method] === 'function') view[method](arg);
    } catch (_) {}
  }

  [colorProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      const inherited = this.style[colorProperty.sourceKey] === 1;
      // A button's text has a color of its own, also in the elements inside it.
      const own = inherited && ((this[formPart_] === 'button' && !ViewBase.preflight) || !!this.parent?.[ownTextColor_]);
      if (own || this[ownTextColor_]) this[ownTextColor_] = own;
      // Duck-typed via normalizeColorValue (robust to cross-core Color instances).
      if (own) style.color = undefined;
      else if (inherited && isControl(this)) style.inheritColor(value);
      else style.color = value;
      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
        // Push the resolved color to the Text container's TextBlock (the default for all runs).
        // Imperative — not during layout.
        try {
          const argb = own ? 0xff000000 : (style as any).color >>> 0 || 0;
          const view = (this as any)._view;
          if (view && argb && typeof view.SetColor === 'function') view.SetColor(argb);
        } catch (_) {}
      }
    }
  }

  [flexWrapProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.flexWrap = value;
    }
  }

  [flexDirectionProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.flexDirection = value;
    }
  }

  [orderProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) style.order = value ?? 0;
  }

  [flexGrowProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.flexGrow = value;
    }
  }

  [flexShrinkProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.flexShrink = value;
    }
  }

  [flexBasisProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.flexBasis = value;
    }
  }

  [alignItemsProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.alignItems = value;
    }
  }

  [alignSelfProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.alignSelf = value;
    }
  }

  get alignContent() {
    return this.style.alignContent;
  }

  set alignContent(value) {
    this.style.alignContent = value;
  }

  [alignContentProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.alignContent = value;
    }
  }

  get justifyItems() {
    return this.style.justifyItems;
  }

  set justifyItems(value) {
    this.style.justifyItems = value;
  }

  [justifyItemsProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.justifyItems = value;
    }
  }

  get justifySelf() {
    return this.style.justifySelf;
  }

  set justifySelf(value) {
    this.style.justifySelf = value;
  }

  [justifySelfProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.justifySelf = value;
    }
  }

  [justifyContentProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.justifyContent = value;
    }
  }

  [leftProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.left = value;
    }
  }

  get right() {
    return this.style.right;
  }

  set right(value: LengthAuto) {
    this.style.right = value;
  }

  [rightProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.right = value;
    }
  }

  get bottom() {
    return this.style.bottom;
  }

  set bottom(value: LengthAuto) {
    this.style.bottom = value;
  }

  [bottomProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.bottom = value;
    }
  }

  [topProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.top = value;
    }
  }

  [minWidthProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.minWidth = value;
    }
  }

  [minHeightProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.minHeight = value;
    }
  }

  [heightProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.height = value;
    }
  }

  [widthProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.width = value;
    }
  }

  // @ts-ignore core declares maxWidth as a field on View
  set maxWidth(value: LengthAuto | CoreTypes.PercentLengthType) {
    this.style.maxWidth = value as CoreTypes.PercentLengthType;
  }

  // @ts-ignore
  get maxWidth(): CoreTypes.PercentLengthType {
    return this.style.maxWidth;
  }

  // @ts-ignore core declares maxHeight as a field on View
  set maxHeight(value: LengthAuto | CoreTypes.PercentLengthType) {
    this.style.maxHeight = value as CoreTypes.PercentLengthType;
  }

  // @ts-ignore
  get maxHeight(): CoreTypes.PercentLengthType {
    return this.style.maxHeight;
  }

  [maxWidthProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.maxWidth = value;
    }
  }

  [maxHeightProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.maxHeight = value;
    }
  }

  _redrawNativeBackground(value: any): void {}

  [backgroundInternalProperty.getDefault](): any {
    if (__ANDROID__ || __APPLE__) return null;
    // @ts-ignore
    return super[backgroundInternalProperty.getDefault]?.();
  }

  [marginProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.marginCss = value;
    }
  }

  [marginLeftProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.marginLeft = masonLength(value);
    }
  }

  [marginRightProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.marginRight = masonLength(value);
    }
  }

  [marginBottomProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.marginBottom = masonLength(value);
    }
  }

  [marginTopProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.marginTop = masonLength(value);
    }
  }

  get padding() {
    return this.style.padding;
  }

  set padding(value) {
    this.style.padding = value;
  }

  [paddingProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.paddingCss = value;
    }
  }

  [paddingLeftProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.paddingLeft = masonLength(value);
    }
  }

  [paddingRightProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.paddingRight = masonLength(value);
    }
  }

  [paddingTopProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.paddingTop = masonLength(value);
    }
  }

  [paddingBottomProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.paddingBottom = masonLength(value);
    }
  }

  set gap(value: Length) {
    this.style.gap = value as never;
  }

  get gap(): Length {
    return this.style.gap as Length;
  }

  set gridGap(value: Length) {
    this.style.gridGap = value;
  }

  get gridGap(): Length {
    return this.style.gridGap as Length;
  }

  set rowGap(value: Length) {
    this.style.rowGap = value as never;
  }

  get rowGap(): Length {
    return this.style.rowGap as Length;
  }

  [rowGapProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.rowGap = value;
    }
  }

  set columnGap(value: Length) {
    this.style.columnGap = value as never;
  }

  get columnGap(): Length {
    return this.style.columnGap as Length;
  }

  [columnGapProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.columnGap = value;
    }
  }

  set gridColumnStart(value: string) {
    this.style.gridColumnStart = value;
  }

  get gridColumnStart(): string {
    return this.style.gridColumnStart;
  }

  [gridColumnStartProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridColumnStart = value;
    }
  }

  set gridColumnEnd(value: string) {
    this.style.gridColumnEnd = value;
  }

  get gridColumnEnd(): string {
    return this.style.gridColumnEnd;
  }

  [gridColumnEndProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridColumnEnd = value;
    }
  }

  get gridColumn(): string {
    return this.style.gridColumn;
  }

  set gridColumn(value: string) {
    this.style.gridColumn = value;
  }

  [gridColumnProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridColumn = value;
    }
  }

  set gridRowStart(value: string) {
    this.style.gridRowStart = value;
  }

  get gridRowStart(): string {
    return this.style.gridRowStart;
  }

  [gridRowStartProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridRowStart = value;
    }
  }

  set gridRowEnd(value: string) {
    this.style.gridRowEnd = value;
  }

  get gridRowEnd(): string {
    return this.style.gridRowEnd;
  }

  [gridRowEndProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridRowEnd = value;
    }
  }

  get gridRow(): string {
    return this.style.gridRow;
  }

  set gridRow(value: string) {
    this.style.gridRow = value;
  }

  [gridRowProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridRow = value;
    }
  }

  set gridTemplateRows(value: string) {
    this.style.gridTemplateRows = value;
  }

  get gridTemplateRows(): string {
    return this.style.gridTemplateRows;
  }

  [gridTemplateRowsProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridTemplateRows = value;
    }
  }

  set gridTemplateColumns(value: string) {
    this.style.gridTemplateColumns = value;
  }

  get gridTemplateColumns(): string {
    return this.style.gridTemplateColumns;
  }

  [gridTemplateColumnsProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridTemplateColumns = value;
    }
  }

  set gridAutoColumns(value: string) {
    this.style.gridAutoColumns = value;
  }

  get gridAutoColumns(): string {
    return this.style.gridAutoColumns;
  }

  [gridAutoColumnsProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridAutoColumns = value;
    }
  }

  set gridAutoRows(value: string) {
    this.style.gridAutoRows = value;
  }

  get gridAutoRows(): string {
    return this.style.gridAutoRows;
  }

  [gridAutoRowsProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridAutoRows = value;
    }
  }

  set gridAutoFlow(value: GridAutoFlow) {
    this.style.gridAutoFlow = value;
  }

  get gridAutoFlow(): GridAutoFlow {
    return this.style.gridAutoFlow;
  }

  [gridAutoFlowProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridAutoFlow = value;
    }
  }

  set gridLanesDirection(value: GridLanesDirection) {
    this.style.gridLanesDirection = value;
  }

  get gridLanesDirection(): GridLanesDirection {
    return this.style.gridLanesDirection;
  }

  [gridLanesDirectionProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridLanesDirection = value;
    }
  }

  set fitTolerance(value: string) {
    this.style.fitTolerance = value;
  }

  get fitTolerance(): string {
    return this.style.fitTolerance;
  }

  [fitToleranceProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.fitTolerance = value;
    }
  }

  set gridArea(value: string) {
    this.style.gridArea = value;
  }

  get gridArea(): string {
    return this.style.gridArea;
  }

  [gridAreaProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridArea = value;
    }
  }

  set gridTemplateAreas(value: string) {
    this.style.gridTemplateAreas = value;
  }

  get gridTemplateAreas(): string {
    return this.style.gridTemplateAreas;
  }

  [gridTemplateAreasProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.gridTemplateAreas = value;
    }
  }

  [fontSizeProperty.setNative](value: Length) {
    // @ts-ignore
    const helper = this._styleHelper;
    if (!helper) return;
    const scale = this[uaFontScale_];
    if (value == null || (value as unknown) === '') {
      // Reset: a heading goes back to its em default.
      if (scale) helper.fontSize = { value: scale, unit: '%' };
      return;
    }
    helper.fontSize = value;
    const factor = inheritedFontScale(this);
    if (factor === 1) return;
    // The helper parsed the value (core passes mason views the raw CSS string).
    const size = helper.fontSize;
    if (typeof size === 'number') {
      helper.fontSize = size * factor;
    } else if (scale) {
      // A relative size: the em default already resolves against the parent natively.
      helper.fontSize = { value: scale, unit: '%' };
    }
  }

  [fontWeightProperty.setNative](value) {
    // @ts-ignore
    if (this._styleHelper) {
      //@ts-ignore
      this._styleHelper.fontWeight = value;
    }
  }

  [fontStyleProperty.setNative](value) {
    // @ts-ignore
    if (this._styleHelper) {
      //@ts-ignore
      this._styleHelper.fontStyle = value;
    }
  }

  set flexFlowProperty(value) {
    this.style.flexFlow = value;
  }

  get flexFlowProperty() {
    return this.style.flexFlow;
  }

  set inset(value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.insetCss = value;
    }
  }

  get inset() {
    return this.style.inset;
  }

  set textOverFlow(value) {
    this.style.textOverflow = value;
  }

  get textOverFlow() {
    return this.style.textOverflow;
  }

  [textOverFlowProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.textOverflow = value;
    }
  }

  [clearProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.clear = value;
    }
  }

  [floatProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.float = value;
    }
  }

  [cornerShapeProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      style.cornerShape = value;
    }
  }

  [boxShadowProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.boxShadow = value;
      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
        const nv: any = (this as any).nativeViewProtected ?? (this as any)._view;
        if (nv) {
          const current = (style as any).color >>> 0 || 0xff000000;
          NativeScript.Mason.Css.SetBoxShadow(nv, typeof value === 'string' ? value.trim() : '', current, style.emBasis(), cssUnits.rootFontSize);
        }
      }
    }
  }

  // Core's scale/rotate/translate on Windows. Core's own TransformGroup never renders on a Mason
  // element, so View.rotate etc. did nothing; they're set natively as one matrix instead. CSS
  // keyframes and animate() play them per frame (css-keyframes.ts).
  updateNativeTransform() {
    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__)) {
      // @ts-ignore
      return super.updateNativeTransform?.();
    }
    const native = this.nativeViewProtected;
    if (!native) return;
    const self = this as any;
    const origin = this._windowsTransformOrigin(native);
    NativeScript.Mason.Css.SetTransforms(native, typeof self.scaleX === 'number' ? self.scaleX : 1, typeof self.scaleY === 'number' ? self.scaleY : 1, self.rotate || 0, self.translateX || 0, self.translateY || 0, origin.x, origin.y);
  }

  // CSS transform-origin when set, else core's originX/originY. RenderTransformOrigin is shared
  // by every part of the element's transform.
  _windowsTransformOrigin(native: any): { x: number; y: number } {
    const self = this as any;
    // @ts-ignore
    const css = this._styleHelper?.transformOriginFraction?.(native?.ActualWidth ?? 0, native?.ActualHeight ?? 0);
    return css ?? { x: self.originX ?? 0.5, y: self.originY ?? 0.5 };
  }

  _windowsTransformValue: unknown;

  _applyWindowsTransform(value = this._windowsTransformValue) {
    // @ts-ignore
    const style = this._styleHelper;
    const nv: any = (this as any).nativeViewProtected ?? (this as any)._view;
    this._windowsTransformValue = value;
    if (!style || !nv) return;
    try {
      const origin = this._windowsTransformOrigin(nv);
      NativeScript.Mason.Css.SetTransform(nv, typeof value === 'string' ? value.trim() : '', nv.ActualWidth ?? 0, nv.ActualHeight ?? 0, style.emBasis(), cssUnits.rootFontSize);
      NativeScript.Mason.Css.SetTransformOrigin(nv, origin.x, origin.y);
    } catch (_) {}
  }

  animate(options: any) {
    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__) || !options || !('rotate' in options || 'scale' in options || 'translate' in options)) {
      return super.animate(options);
    }
    // Core's storyboards would animate a transform that doesn't show on a Mason view.
    const { rotate, scale, translate, ...rest } = options;
    const core = ['opacity', 'backgroundColor', 'width', 'height'].some((key) => key in rest) ? super.animate(rest) : null;
    const transforms = animateTransforms(this as never, options);
    const promise: any = Promise.all([core, transforms.done]).then(() => undefined);
    promise.cancel = () => {
      transforms.cancel();
      core?.cancel?.();
    };
    return promise;
  }

  [originXProperty.setNative](value: number) {
    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__)) {
      // @ts-ignore
      return super[originXProperty.setNative]?.(value);
    }
    this.updateNativeTransform();
  }

  [originYProperty.setNative](value: number) {
    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__)) {
      // @ts-ignore
      return super[originYProperty.setNative]?.(value);
    }
    this.updateNativeTransform();
  }

  [transformProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      // @ts-ignore
      style.transform = value;
      // Windows: transform isn't read from the buffer; it becomes the panel's RenderTransform.
      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) this._applyWindowsTransform(value);
    }
  }
}

textProperty.register(ViewBase);

for (const property of [translateXProperty, translateYProperty, scaleXProperty, scaleYProperty, rotateProperty, rotateXProperty, rotateYProperty]) {
  const coreSetNative = Object.getPrototypeOf(ViewBase.prototype)[property.setNative];
  if (!coreSetNative) continue;
  ViewBase.prototype[property.setNative] = function (this: ViewBase, value: unknown) {
    if ((this.style as any).masonTransformDeclaration) return;
    coreSetNative.call(this, value);
  };
}
// The element's own style has it, as the web's.
(ViewBase.prototype as any)[(corePerspectiveProperty as any).setNative] = () => {};

// Core's Windows Font resolves app/fonts files to an ms-appx URI (and generics to system fonts);
// the bare family name only finds installed fonts.
export function windowsFontSource(font: any): string {
  try {
    const source = font?.getWindowsFontDescriptor?.()?.fontFamilyNative?.Source;
    if (source) return String(source);
  } catch (_) {}
  return String((font && typeof font === 'object' ? font.fontFamily : '') ?? '');
}

// core's ValueSource.Local
const LOCAL_SOURCE = 3;

const SIDES = ['top', 'right', 'bottom', 'left'];
const BORDER_SIDES = SIDES.flatMap((side) => [`border-${side}`, `border-${side}-width`, `border-${side}-style`, `border-${side}-color`]);

/** The longhands a style attribute's shorthand also sets. */
const INLINE_LONGHANDS: Record<string, readonly string[]> = {
  margin: SIDES.map((side) => `margin-${side}`),
  padding: SIDES.map((side) => `padding-${side}`),
  inset: SIDES,
  border: ['border-width', 'border-style', 'border-color', ...BORDER_SIDES],
  'border-width': SIDES.map((side) => `border-${side}-width`),
  'border-style': SIDES.map((side) => `border-${side}-style`),
  'border-color': SIDES.map((side) => `border-${side}-color`),
  ...Object.fromEntries(SIDES.map((side) => [`border-${side}`, [`border-${side}-width`, `border-${side}-style`, `border-${side}-color`]])),
  'border-radius': ['border-top-left-radius', 'border-top-right-radius', 'border-bottom-right-radius', 'border-bottom-left-radius'],
  flex: ['flex-grow', 'flex-shrink', 'flex-basis'],
  gap: ['row-gap', 'column-gap'],
  overflow: ['overflow-x', 'overflow-y'],
  'text-decoration': ['text-decoration-line', 'text-decoration-style', 'text-decoration-color', 'text-decoration-thickness'],
};

/** Inherited properties, by core style name: core also holds the attribute's value, so it hands it to descendants. */
const INLINE_INHERITED: Record<string, string> = {
  color: 'color',
  'font-size': 'fontSize',
  'font-weight': 'fontWeight',
  'font-style': 'fontStyle',
  'line-height': 'lineHeight',
  'letter-spacing': 'letterSpacing',
  'text-align': 'textAlignment',
  'text-transform': 'textTransform',
  'white-space': 'whiteSpace',
  'list-style-type': 'listStyleType',
  'list-style-position': 'listStylePosition',
};

const IMPORTANT = /\s*!important\s*$/i;

// The view whose own inherited values are being set in core: mason-core already wrote them.
let inlineMirroring: any = null;

/** Applies a style attribute: mason-core writes what the style buffer holds, core the rest. */
export function applyInlineStyle(view: any, block: string) {
  if (cssDiagnosticsEnabled()) reportUnknownProperties(view, splitDeclarations(block));
  const rest: [string, string][] | null = view._styleHelper?.applyInlineDeclarations?.(block) ?? null;
  if (!rest) {
    view.setInlineStyle(block);
    return;
  }
  const left = new Set(rest.map(([name]) => name));
  const guard = new Set<string>();
  const inherited: [string, string][] = [];
  for (const [name, value] of splitDeclarations(block)) {
    if (left.has(name)) continue;
    guard.add(name);
    const longhands = INLINE_LONGHANDS[name];
    if (longhands) for (const longhand of longhands) guard.add(longhand);
    const key = INLINE_INHERITED[name];
    if (key) inherited.push([key, value.replace(IMPORTANT, '')]);
  }
  if (guard.size) view[inlineNative_] = guard;
  if (inherited.length) {
    inlineMirroring = view;
    try {
      for (const [key, value] of inherited) {
        try {
          view.style[key] = value;
        } catch (_) {}
      }
    } finally {
      inlineMirroring = null;
    }
  }
  if (rest.length) view.setInlineStyle(rest.map(([name, value]) => `${name}:${value}`).join(';'));
}

/** `name: value` pairs split on top-level `;`, names lowercased. */
function splitDeclarations(block: string): [string, string][] {
  const out: [string, string][] = [];
  let depth = 0;
  let quote = '';
  let start = 0;
  const push = (end: number) => {
    const part = block.slice(start, end);
    const colon = part.indexOf(':');
    const name = colon > 0 ? part.slice(0, colon).trim().toLowerCase() : '';
    if (name) out.push([name, part.slice(colon + 1).trim()]);
    start = end + 1;
  };
  for (let i = 0; i < block.length; i++) {
    const c = block[i];
    if (quote) {
      if (c === quote) quote = '';
    } else if (c === '"' || c === "'") quote = c;
    else if (c === '(') depth++;
    else if (c === ')') depth = Math.max(0, depth - 1);
    else if (c === ';' && depth === 0) push(i);
  }
  push(block.length);
  return out;
}

/** Whether a style attribute wrote `name` natively and core's value ranks below it. An app's own value lifts the guard. */
function inlineGuarded(view: any, name: string, sourceKey: symbol): boolean {
  const guard: Set<string> | undefined = view[inlineNative_];
  if (!guard?.has(name)) return false;
  if (view === inlineMirroring || (view.style?.[sourceKey] ?? 0) < LOCAL_SOURCE) return true;
  guard.delete(name);
  return false;
}

// Logical margins, padding, insets and sizes: see properties.ts.
for (const { property, group, slot, physical } of logicalLonghands) {
  ViewBase.prototype[property.setNative] = function (this: ViewBase, value: unknown) {
    if (this[inlineNative_] && inlineGuarded(this, physical, property.sourceKey)) return;
    // @ts-ignore
    this._styleHelper?.setLogical(group, slot, value === property.defaultValue ? undefined : value);
  };
}

// Logical borders, corners and overflow: see logical-boxes.ts.
for (const property of writtenLonghands) {
  (ViewBase.prototype as any)[property.setNative] = function (this: any, value: unknown) {
    const style = this._styleHelper;
    if (style) style[property.name] = value;
  };
}
installLogicalBoxes(ViewBase.prototype);
defineAria(ViewBase.prototype);

// Mason paints padding, borders and backgrounds itself, so core can skip deriving them (Windows still paints through core).
if (__ANDROID__ || __APPLE__) (ViewBase.prototype as any)._appliesOwnBoxStyle = true;

if (__HARMONYOS__) {
  const prototype = ViewBase.prototype as any;
  // The element's node lives as long as the element, which outlives a teardown.
  prototype._ownsNode = false;
  // Core clips the nodes of its layouts.
  prototype._layoutKind = 0;
  prototype.onLayout = function (this: ViewBase, left: number, top: number, right: number, bottom: number) {
    (masonEngine() as any).LayOut(this, right - left, bottom - top);
  };
  Object.defineProperty(prototype, 'harmonyos', {
    configurable: true,
    get(this: any) {
      return this._view;
    },
  });
}

// Native setters only write the style buffer, so css values can reach it as they apply instead of on a replay after load.
if (__ANDROID__ || __APPLE__) (ViewBase.prototype as any)._eagerNativeSetters = true;

// UA heading font sizes by TextType (h1 to h6), in em of the parent's font size.
export const UA_FONT_SCALE: Record<number, number> = { 4: 2, 5: 1.5, 6: 1.17, 7: 1, 8: 0.83, 9: 0.67 };

// Margins Mason resolved in its last layout, in device px: top, right, bottom, left.
function computedMargins(view: any): number[] | null {
  const native = view[native_] as any;
  if (!native) return null;
  if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
    let dips: number[] | null = null;
    if (__WINDOWS__) {
      const l = native.Node?.GetShallowLayout?.();
      if (l) dips = [l.MarginTop, l.MarginRight, l.MarginBottom, l.MarginLeft];
    } else {
      dips = native.Margins?.() ?? null;
    }
    // These engines lay out in DIPs.
    return dips && dips.map((v) => Utils.layout.toDevicePixels(v));
  }
  if (__ANDROID__) {
    const node = native.getNode?.();
    return node ? [node.getComputedMarginTop(), node.getComputedMarginRight(), node.getComputedMarginBottom(), node.getComputedMarginLeft()] : null;
  }
  const node = nativeNodeOf(view, native);
  if (!node) return null;
  const l = node.computedLayout;
  return l ? [l.marginTop, l.marginRight, l.marginBottom, l.marginLeft] : null;
}

// core fills effectiveMargin* only for views its layouts measure, and always before reading
// them, so a value it set wins. The rest report Mason's margins, which is what the inspector reads.
['effectiveMarginTop', 'effectiveMarginRight', 'effectiveMarginBottom', 'effectiveMarginLeft'].forEach((name, side) => {
  const set = Symbol(name);
  Object.defineProperty(ViewBase.prototype, name, {
    configurable: true,
    get(this: any) {
      return this[set] ?? computedMargins(this)?.[side] ?? 0;
    },
    set(this: any, value: number) {
      this[set] = value;
    },
  });
});

// core's ValueSource.Inherited
const INHERITED_SOURCE = 1;

// core hands an inherited font size down unchanged, but a heading on the way
// scales it (2em, 1.5em, ...): multiply in every inheriting heading up to the
// ancestor that set the size.
function inheritedFontScale(view: any): number {
  let scale = 1;
  for (let v = view; v && v.style?.[fontSizeProperty.sourceKey] === INHERITED_SOURCE; v = v.parent) {
    scale *= v[uaFontScale_] ?? 1;
  }
  return scale;
}

export class TextBase extends ViewBase {
  textContent: string;

  [fontInternalProperty.setNative](value: any) {
    if (!(__WINDOWS__ || __LINUX__ || __HARMONYOS__)) return;
    // @ts-ignore
    const view = (this as any)._view;
    if (!view || typeof view.SetFontFamily !== 'function') return;
    try {
      view.SetFontFamily(windowsFontSource(value));
    } catch (_) {}
  }

  [textWrapProperty.setNative](value) {
    // @ts-ignore
    const style = this._styleHelper;
    if (style) {
      switch (value) {
        case 'false':
        case false:
        case 'nowrap':
          style.textWrap = MasonTextWrap.NoWrap;
          break;
        case true:
        case 'true':
        case 'wrap':
          style.textWrap = MasonTextWrap.Wrap;
          break;
        case 'balance':
          style.textWrap = MasonTextWrap.Balance;
          break;
      }
    }
  }
}

textContentProperty.register(ViewBase);

const BUTTON_TYPES = ['submit', 'reset', 'button'];

export class ButtonBase extends TextBase {
  /** What a click does to the button's form: `submit` it, `reset` it, or nothing for `button`. */
  declare type: 'submit' | 'reset' | 'button';
  declare name: string;
  declare value: string;
  _defaultTabIndex(): number {
    return 0;
  }

  onLoaded() {
    super.onLoaded();
    controlLoaded(this);
  }

  onUnloaded() {
    controlUnloaded(this);
    super.onUnloaded();
  }

  _attributeChanged(name: string) {
    if (name === 'type' && this.isLoaded) wireControl(this);
  }
}

defineControl(ButtonBase, 'button');
defineAttribute(ButtonBase, 'type', 'submit', (value) => (BUTTON_TYPES.includes(value) ? value : 'submit'));
defineAttribute(ButtonBase, 'name', '', String);
defineAttribute(ButtonBase, 'value', '', String);
defineAttribute(ButtonBase, 'formNoValidate', false, flag);

if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
  const guarded = [
    displayProperty,
    positionProperty,
    boxSizingProperty,
    overflowXProperty,
    overflowYProperty,
    floatProperty,
    clearProperty,
    directionProperty,
    flexDirectionProperty,
    flexWrapProperty,
    orderProperty,
    flexGrowProperty,
    flexShrinkProperty,
    flexBasisProperty,
    alignItemsProperty,
    alignSelfProperty,
    alignContentProperty,
    justifyItemsProperty,
    justifySelfProperty,
    justifyContentProperty,
    rowGapProperty,
    columnGapProperty,
    widthProperty,
    heightProperty,
    minWidthProperty,
    minHeightProperty,
    maxWidthProperty,
    maxHeightProperty,
    topProperty,
    rightProperty,
    bottomProperty,
    leftProperty,
    aspectRatioProperty,
    zIndexProperty,
    marginProperty,
    marginTopProperty,
    marginRightProperty,
    marginBottomProperty,
    marginLeftProperty,
    paddingProperty,
    paddingTopProperty,
    paddingRightProperty,
    paddingBottomProperty,
    paddingLeftProperty,
    borderTopWidthProperty,
    borderRightWidthProperty,
    borderBottomWidthProperty,
    borderLeftWidthProperty,
    borderTopStyleProperty,
    borderRightStyleProperty,
    borderBottomStyleProperty,
    borderLeftStyleProperty,
    borderColorProperty,
    borderTopColorProperty,
    borderRightColorProperty,
    borderBottomColorProperty,
    borderLeftColorProperty,
    borderRadiusProperty,
    borderTopLeftRadiusProperty,
    borderTopRightRadiusProperty,
    borderBottomRightRadiusProperty,
    borderBottomLeftRadiusProperty,
    cornerShapeProperty,
    colorProperty,
    fontSizeProperty,
    fontWeightProperty,
    fontStyleProperty,
    lineHeightProperty,
    letterSpacingProperty,
    textAlignmentProperty,
    textDecorationProperty,
    textOverFlowProperty,
    textWrapProperty,
    listStyleTypeProperty,
    listStylePositionProperty,
  ];
  for (const proto of [ViewBase.prototype, TextBase.prototype]) {
    for (const property of guarded) {
      if (!Object.prototype.hasOwnProperty.call(proto, property.setNative)) continue;
      const setNative = proto[property.setNative];
      const { cssLocalName, sourceKey } = property as any;
      proto[property.setNative] = function (this: ViewBase, value: unknown) {
        if (this[inlineNative_] && inlineGuarded(this, cssLocalName, sourceKey)) return;
        return setNative.call(this, value);
      };
    }
  }
}

// @ts-ignore
export const srcProperty = new Property<ImageBase, string>({
  name: 'src',
  defaultValue: '',
});

export class ImageBase extends ViewBase {
  get _hasGeneratedContent() {
    return false;
  }

  src: string;
  private _alt: string | undefined;

  /** What the image shows, for screen readers; empty for one that is only decoration. */
  get alt(): string {
    return this._alt ?? '';
  }

  set alt(value: string) {
    this._alt = value == null ? undefined : String(value);
    this._hasAriaDefaults = true;
    applyAria(this, 'aria-label');
    applyAria(this, 'role');
  }

  _ariaDefault(attribute: string): string | undefined {
    if (this._alt === undefined) return undefined;
    if (attribute === 'role') return this._alt ? 'img' : 'none';
    return attribute === 'aria-label' ? this._alt : undefined;
  }
}

srcProperty.register(ImageBase);

export class Event {
  [native_];
  [eventType_]: string | undefined;

  get bubbles() {
    if (__ANDROID__) {
      return this[native_]?.getBubbles();
    }

    if (__APPLE__) {
      return this[native_]?.bubbles;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.Bubbles ?? false;
    }

    return false;
  }

  get cancelable() {
    if (__ANDROID__) {
      return this[native_]?.getCancelable();
    }

    if (__APPLE__) {
      return this[native_]?.cancelable;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.Cancelable ?? false;
    }

    return false;
  }

  get isComposing() {
    if (__ANDROID__) {
      return this[native_]?.isComposing();
    }

    if (__APPLE__) {
      return this[native_]?.isComposing;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.IsComposing ?? false;
    }

    return false;
  }

  get timeStamp() {
    if (__ANDROID__) {
      return this[native_]?.getTimeStamp();
    }

    if (__APPLE__) {
      return this[native_]?.timeStamp;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.TimeStamp ?? 0;
    }

    return 0;
  }

  get defaultPrevented() {
    if (__ANDROID__) {
      return this[native_]?.getDefaultPrevented();
    }

    if (__APPLE__) {
      return this[native_]?.defaultPrevented;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.DefaultPrevented ?? false;
    }

    return false;
  }

  get propagationStopped() {
    if (__ANDROID__) {
      return this[native_]?.getPropagationStopped();
    }

    if (__APPLE__) {
      return this[native_]?.propagationStopped;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.PropagationStopped ?? false;
    }

    return false;
  }

  get immediatePropagationStopped() {
    if (__ANDROID__) {
      return this[native_]?.getImmediatePropagationStopped();
    }

    if (__APPLE__) {
      return this[native_]?.immediatePropagationStopped;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.ImmediatePropagationStopped ?? false;
    }

    return false;
  }

  get currentTarget() {
    // DOM semantics: the element the listener is attached to, not the raw
    // native view. `_target` is set to that same owner at every dispatch
    // site (_registerNativeEvent), so reuse it here.
    return this['_target'];
  }

  stopImmediatePropagation(): void {
    if (__ANDROID__) {
      return this[native_]?.stopImmediatePropagation();
    }

    if (__APPLE__) {
      return this[native_]?.stopImmediatePropagation();
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.StopImmediatePropagation();
    }
  }

  stopPropagation(): void {
    if (__ANDROID__) {
      return this[native_]?.stopPropagation();
    }

    if (__APPLE__) {
      return this[native_]?.stopPropagation();
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.StopPropagation();
    }
  }

  preventDefault(): void {
    if (__ANDROID__) {
      return this[native_]?.preventDefault();
    }

    if (__APPLE__) {
      return this[native_]?.preventDefault();
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.PreventDefault();
    }
  }

  // Writable on purpose, unlike the DOM's read-only `Event.type`. Aliases
  // (e.g. 'tap') are folded onto the native name ('click') before the event
  // reaches JS; a host framework's DOM shim relabels it back to the name the
  // listener was registered under and re-dispatches, which needs a working
  // setter or the relabel is silently dropped and the listener never fires.
  get type(): string {
    const override = this[eventType_];
    if (override !== undefined) {
      return override;
    }
    if (__ANDROID__) {
      return this[native_]?.getType();
    }
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.Type;
    }
    return this[native_]?.type;
  }

  set type(value: string) {
    this[eventType_] = value;
  }

  // DOM MouseEvent.button: 0 = primary button. Mason's touch-originated
  // click has no native concept of mouse buttons, but callers checking
  // `e.button === 0` (e.g. a router's <Link> onClick guard) expect this.
  get button(): number {
    return 0;
  }

  set button(_: number) {}

  get target(): any {
    // The element the event started at, which differs from currentTarget once it bubbles.
    const nativeEvent = this[native_];
    const nativeTarget = __ANDROID__ ? nativeEvent?.getTarget?.() : __APPLE__ ? nativeEvent?.target : __WINDOWS__ || __LINUX__ || __HARMONYOS__ ? nativeEvent?.Target : null;
    const current = this['_target'];
    if (nativeTarget && nativeTarget !== nativeViewFor(current)) {
      const found = nativeOwnerFor(nativeTarget) ?? findOwnerForNativeView(current, nativeTarget);
      if (found) return found;
    }
    return current;
  }

  set target(_: any) {}

  get object(): any {
    return this['_target'];
  }

  get eventName(): string {
    return this.type;
  }
  set currentTarget(_: any) {}
  set bubbles(_: boolean) {}
  set cancelable(_: boolean) {}
  set timeStamp(_: number) {}
  set defaultPrevented(_: boolean) {}
}

export class InputEvent extends Event {
  get data() {
    if (__ANDROID__) {
      if (this[native_] instanceof org.nativescript.mason.masonkit.events.FileInputEvent) {
        const data = this[native_]?.getRawData();
        if (!data) {
          return null;
        }
        const ret = [];
        const size = data.size();
        for (let i = 0; i < size; i++) {
          ret.push(data.get(i).toString());
        }
        return ret;
      }
      return this[native_]?.getData();
    }

    if (__APPLE__) {
      if (this[native_] instanceof MasonFileInputEvent) {
        const data = this[native_]?.rawData;
        if (!data) {
          return null;
        }
        const ret = [];
        const size = data.count;
        for (let i = 0; i < size; i++) {
          const item = data.objectAtIndex(i) as NSURL;
          ret.push(item.absoluteString);
        }
        return ret;
      }

      return this[native_]?.data;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      const files = this[native_]?.Files;
      if (Array.isArray(files)) return files;
      if (files) {
        const ret = [];
        const size = files.Size;
        for (let i = 0; i < size; i++) {
          ret.push(files.GetAt(i));
        }
        return ret;
      }
      // An empty string for an edit without text, unless it emptied a composition.
      return this[native_]?.Data || (this.inputType === 'insertCompositionText' ? '' : null);
    }

    return false;
  }

  get inputType() {
    if (__ANDROID__) {
      return this[native_]?.getInputType();
    }

    if (__APPLE__) {
      return this[native_]?.inputType;
    }

    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
      return this[native_]?.InputType ?? '';
    }

    return false;
  }
}

export class CompositionEvent extends Event {
  get data(): string {
    const native = this[native_];
    return (__ANDROID__ ? native?.getData() : (native?.Data ?? native?.data)) ?? '';
  }
}

export class KeyboardEvent extends Event {
  get key(): string {
    const native = this[native_];
    return native?.Key ?? native?.key ?? '';
  }

  /** The physical key, whatever the layout: `KeyA`, `ArrowLeft`, `Space`. */
  get code(): string {
    const native = this[native_];
    return native?.Code ?? native?.code ?? '';
  }

  get repeat(): boolean {
    const native = this[native_];
    return native?.Repeat ?? native?.repeat ?? false;
  }

  get ctrlKey(): boolean {
    const native = this[native_];
    return native?.CtrlKey ?? native?.ctrlKey ?? false;
  }

  get shiftKey(): boolean {
    const native = this[native_];
    return native?.ShiftKey ?? native?.shiftKey ?? false;
  }

  get altKey(): boolean {
    const native = this[native_];
    return native?.AltKey ?? native?.altKey ?? false;
  }

  get metaKey(): boolean {
    const native = this[native_];
    return native?.MetaKey ?? native?.metaKey ?? false;
  }
}

// Reads a native PointerEvent field: a Kotlin getter, an Obj-C property, or a WinRT/GTK PascalCase property.
function pointerField(event: Event, name: string, androidGetter: string, pascal: string): any {
  const native = event[native_];
  if (!native) return undefined;
  if (__ANDROID__) return native[androidGetter]?.();
  if (__APPLE__) return native[name];
  if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) return native[pascal];
  return undefined;
}

function relatedTargetOf(event: Event): any {
  const related = pointerField(event, 'relatedTarget', 'getRelatedTarget', 'RelatedTarget');
  if (!related) return null;
  const known = nativeOwnerFor(related);
  if (known) return known;
  // It can be anywhere in the tree, not just under the listener.
  let root = event['_target'];
  while (root?.parent) root = root.parent;
  const found: any = findOwnerForNativeView(root, related);
  found?._rememberNativeOwner?.(related);
  return found;
}

/** DOM FocusEvent: `relatedTarget` is the element the focus came from or goes to. */
export class FocusEvent extends Event {
  get relatedTarget(): any {
    return relatedTargetOf(this);
  }
}

/** DOM PointerEvent. Coordinates are CSS pixels; client coordinates are relative to the window. */
export class PointerEvent extends Event {
  private _num(name: string): number {
    const pascal = name[0].toUpperCase() + name.slice(1);
    return pointerField(this, name, 'get' + pascal, pascal) ?? 0;
  }

  private _flag(name: string): boolean {
    const pascal = name[0].toUpperCase() + name.slice(1);
    return !!pointerField(this, name, 'get' + pascal, pascal);
  }

  get pointerId(): number {
    return this._num('pointerId');
  }
  get pointerType(): string {
    return pointerField(this, 'pointerType', 'getPointerType', 'PointerType') ?? '';
  }
  get isPrimary(): boolean {
    return !!pointerField(this, 'isPrimary', 'isPrimary', 'IsPrimary');
  }
  get clientX(): number {
    return this._num('clientX');
  }
  get clientY(): number {
    return this._num('clientY');
  }
  get screenX(): number {
    return this._num('screenX');
  }
  get screenY(): number {
    return this._num('screenY');
  }
  get pageX(): number {
    return this.clientX;
  }
  get pageY(): number {
    return this.clientY;
  }
  get x(): number {
    return this.clientX;
  }
  get y(): number {
    return this.clientY;
  }
  /** Relative to the target element's top-left corner. */
  get offsetX(): number {
    return this._num('offsetX');
  }
  get offsetY(): number {
    return this._num('offsetY');
  }
  get movementX(): number {
    return this._num('movementX');
  }
  get movementY(): number {
    return this._num('movementY');
  }
  get button(): number {
    return this._num('button');
  }
  set button(_: number) {}
  get buttons(): number {
    return this._num('buttons');
  }
  get width(): number {
    return this._num('width') || 1;
  }
  get height(): number {
    return this._num('height') || 1;
  }
  get pressure(): number {
    return this._num('pressure');
  }
  get tangentialPressure(): number {
    return this._num('tangentialPressure');
  }
  get tiltX(): number {
    return this._num('tiltX');
  }
  get tiltY(): number {
    return this._num('tiltY');
  }
  get twist(): number {
    return this._num('twist');
  }
  get ctrlKey(): boolean {
    return this._flag('ctrlKey');
  }
  get shiftKey(): boolean {
    return this._flag('shiftKey');
  }
  get altKey(): boolean {
    return this._flag('altKey');
  }
  get metaKey(): boolean {
    return this._flag('metaKey');
  }

  /** pointerover/out/enter/leave: the element the pointer came from or went to. */
  get relatedTarget(): any {
    return relatedTargetOf(this);
  }

  getCoalescedEvents(): PointerEvent[] {
    return [this];
  }

  getPredictedEvents(): PointerEvent[] {
    return [];
  }
}

function wrapNativeEvent(type: string): Event {
  if (POINTER_EVENTS.has(type)) return new PointerEvent();
  switch (type) {
    case 'beforeinput':
    case 'input':
      return new InputEvent();
    case 'keydown':
    case 'keyup':
      return new KeyboardEvent();
    case 'focus':
    case 'blur':
    case 'focusin':
    case 'focusout':
      return new FocusEvent();
    case 'compositionstart':
    case 'compositionupdate':
    case 'compositionend':
      return new CompositionEvent();
    default:
      return new Event();
  }
}

// The text types whose user-agent style sets a weight, slant, family or white-space.
const UA_TEXT_TYPES = new Set([3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 15, 16]);
Object.defineProperty(TextBase.prototype, uaText_, {
  get(this: any) {
    return UA_TEXT_TYPES.has(this._type);
  },
});
Object.defineProperty(ButtonBase.prototype, uaText_, { value: true });
(ViewBase.prototype as any)._isMasonElement = true;
for (const proto of [ViewBase.prototype, TextBase.prototype]) restoreDefaultsIn(proto, _getStyleProperties() as never);
