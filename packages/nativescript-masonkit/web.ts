import { applyUaCss } from './ua-styles';
import { CSSType, Property, Utils, ViewBase, unsetValue } from '@nativescript/core';
import { applyAria } from './aria';
import { contentProperty, generatedScope, generatedText, setGeneratedElement, type GeneratedSlot } from './generated-content';
import { generated_ } from './symbols';
import { connectLabel, controlsOf, defaultAction, defineAttribute, disconnectLabel, entriesOf, fieldsetDisabled, fireEvent, flag, formPart_, labelledControl, resetControl, textOf, validateForm } from './forms';
import { masonDelegate, masonEngine } from './panel-helpers';
// Not from '.': the index re-exports this module, so that import is a cycle.
import { Scroll } from './scroll';
import { Text } from './text';
import { View } from './view';

const enum TextType {
  None = 0,

  P = 1,

  Span = 2,

  Code = 3,

  H1 = 4,

  H2 = 5,

  H3 = 6,

  H4 = 7,

  H5 = 8,

  H6 = 9,

  Li = 10,

  Blockquote = 11,

  B = 12,
  Pre = 13,
  Strong = 14,
  Em = 15,
  I = 16,
  A = 17,
}

/**
 * Block containers extend `Scroll` so any of them can scroll when `overflow`
 * says so, as every block box can in a browser. Neither platform uses the system
 * scroll view (Android: `TwoDScrollView`, iOS: `MasonUIView`), so nesting works.
 * Unlike `<scroll>`, default `visible` overflow neither scrolls nor clips.
 */
class BlockElement extends Scroll {
  get _visibleOverflowScrolls(): boolean {
    return false;
  }
}

@CSSType('div')
export class Div extends BlockElement {}

@CSSType('section')
export class Section extends BlockElement {}

@CSSType('header')
export class Header extends BlockElement {}

@CSSType('footer')
export class Footer extends BlockElement {}

@CSSType('article')
export class Article extends BlockElement {}

@CSSType('main')
export class Main extends BlockElement {}

@CSSType('nav')
export class Nav extends BlockElement {}

@CSSType('aside')
export class Aside extends BlockElement {}

@CSSType('span')
export class Span extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.Span);
  }
}

@CSSType('code')
export class Code extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.Code);
  }
}

@CSSType('h1')
export class H1 extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.H1);
  }
}

@CSSType('h2')
export class H2 extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.H2);
  }
}

@CSSType('h3')
export class H3 extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.H3);
  }
}

@CSSType('h4')
export class H4 extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.H4);
  }
}

@CSSType('h5')
export class H5 extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.H5);
  }
}

@CSSType('h6')
export class H6 extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.H6);
  }
}

@CSSType('p')
export class P extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.P);
  }
}

// Browser UA default for <ul>/<ol>: `margin: 1em 0; padding-inline-start: 40px`
// (16px assumes the standard 16px root font-size, matching ua_defaults.rs's
// convention for the other block tags below). The padding is what reserves
// the marker gutter — `View.kt`'s/`MasonUIView.swift`'s `drawListItemMarkers`
// (see below) draws each marker relative to its `<li>` child's own resolved
// position, so it lands inside whatever space the container's own padding
// already pushed that child into; no separate per-item bookkeeping needed.
function applyListUaDefaults(view: Scroll): void {
  applyUaCss(view, { 'margin-block-start': 16, 'margin-block-end': 16, 'padding-inline-start': 40 });
}

@CSSType('ul')
export class Ul extends BlockElement {
  constructor() {
    super();
    applyListUaDefaults(this);
    // list-style-type inherits, so a list sets its own: a `<ul>` in an `<ol>` keeps its discs.
    applyUaCss(this, { 'list-style-type': View.preflight ? 'none' : 'disc' });
  }
}

@CSSType('ol')
export class Ol extends BlockElement {
  constructor() {
    super();
    applyListUaDefaults(this);
    applyUaCss(this, { 'list-style-type': View.preflight ? 'none' : 'decimal' });
  }
}

@CSSType('li')
export class Li extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.Li);
  }
}

@CSSType('blockquote')
export class Blockquote extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.Blockquote);
  }
}

@CSSType('b')
export class B extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.B);
  }
}

@CSSType('strong')
export class Strong extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.Strong);
  }
}

@CSSType('pre')
export class Pre extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.Pre);
  }
}

@CSSType('em')
export class Em extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.Em);
  }
}

@CSSType('i')
export class I extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.I);
  }
}

@CSSType('a')
export class A extends Text {
  private _href = '';
  private _listening = false;

  constructor() {
    // @ts-ignore
    super(TextType.A);
  }

  /** Navigates on click; the native side already makes `<a>` clickable/focusable. */
  get href(): string {
    return this._href;
  }

  set href(value: string) {
    this._href = value == null ? '' : String(value);
    this._applyTabIndex();
    this._hasAriaDefaults = true;
    // iOS and Android know a link by its tag.
    if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) applyAria(this, 'role');
    this._applyCursor();
    // The native side delivers a click only to registered listeners, so this has
    // to hold one of its own. Registering before the native view exists is fine:
    // ViewBase queues it and replays the queue on initNativeView.
    if (this._href && !this._listening) {
      this._listening = true;
      // @ts-ignore — the renderers' event typing does not cover this.
      this.addEventListener('click', this.followHref);
    }
  }

  _defaultTabIndex(): number {
    return this._href ? 0 : -1;
  }

  _defaultCursor(): string {
    return this._href ? 'pointer' : '';
  }

  _ariaDefault(attribute: string): string | undefined {
    return attribute === 'role' && this._href ? 'link' : undefined;
  }

  initNativeView() {
    super.initNativeView();
    if (!this._href) return;
    this._applyTabIndex();
    this._applyCursor();
  }

  private followHref = (event: any): void => {
    defaultAction(event, () => this._follow());
  };

  private _follow(): void {
    const href = this._href;
    // An in-page fragment has nothing to open; leave it to the app, which is the
    // only thing that knows what its own anchors mean.
    if (!href || href.startsWith('#')) {
      return;
    }
    try {
      Utils.openUrl(href);
    } catch (error) {
      // openUrl throws on a scheme the platform cannot handle; a dead link
      // should not take the app down.
    }
  }
}

// ---------------------------------------------------------------------------
// Remaining HTML elements
// ---------------------------------------------------------------------------
//
// TS-only additions: `TextType` is closed at 18 members, so each phrasing
// element below reuses `Span` and gets its distinguishing style from
// properties that already work.

@CSSType('figure')
export class Figure extends BlockElement {
  constructor() {
    super();
    // Browser UA default: `margin: 1em 40px`.
    applyUaCss(this, { 'margin-block-start': 16, 'margin-block-end': 16, 'margin-inline-start': 40, 'margin-inline-end': 40 });
  }
}

@CSSType('figcaption')
export class Figcaption extends BlockElement {}

@CSSType('address')
export class Address extends BlockElement {}

/** The native Mason view behind a block element, when it exists. */
function nativeOf(view: any): any {
  return view?._view ?? view?.nativeViewProtected;
}

/**
 * Where the native view does `<details>` itself (role + open): it hides the closed content, turns
 * the summary's marker, answers accessibility and toggles on a summary tap, reporting "toggle".
 */
const NATIVE_DETAILS = __WINDOWS__ || __LINUX__ || __HARMONYOS__ || __APPLE__ || __ANDROID__;

declare const kotlin: any;

const enum DetailsRole {
  Details = 1,
  Summary = 2,
}

function setNativeRole(native: any, role: DetailsRole) {
  if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) native.Role = role;
  else if (__APPLE__) native.mason_detailsRole = role;
  else if (__ANDROID__) native.setDetailsRole(role);
}

function setNativeOpen(native: any, open: boolean) {
  if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) native.Open = open;
  else if (__APPLE__) native.mason_detailsOpen = open;
  else if (__ANDROID__) native.setDetailsOpen(open);
}

function isNativeOpen(native: any): boolean {
  if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) return !!native.Open;
  if (__APPLE__) return !!native.mason_detailsOpen;
  if (__ANDROID__) return !!native.getDetailsOpen();
  return false;
}

/** Calls `callback` on the native "toggle" event; returns what removes it. */
function onNativeToggle(native: any, callback: () => void): () => void {
  if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
    const listener = masonDelegate('NativeScript.Mason.EventListener', callback);
    const id = masonEngine().AddEventListener(native, 'toggle', listener);
    return () => masonEngine().RemoveEventListener(native, 'toggle', id);
  }
  if (__APPLE__) {
    const id = native.mason_addEventListener('toggle', callback);
    return () => native.mason_removeEventListenerId('toggle', id);
  }
  if (__ANDROID__) {
    const id = native.addEventListener('toggle', new kotlin.jvm.functions.Function1({ invoke: callback }));
    return () => native.removeEventListener('toggle', id);
  }
  return () => {};
}

/**
 * `<details>`: shows only its first `<summary>` until it's open. `open` is a real property, so
 * `details[open]` rules restyle whenever it changes (a plain attribute never notifies core), and
 * the element also matches `:open`. Opening one closes the others that share its `name`, which is
 * how an accordion stays single-open; every change fires `toggle`.
 */
@CSSType('details')
export class Details extends BlockElement {
  /** `true` when open; `undefined` (no attribute) when closed. */
  open: boolean | undefined;
  name: string;

  /** The first `<summary>` child: what stays visible while closed, and what toggles. */
  get summary(): Summary | null {
    return (this._children.find((child) => child instanceof Summary) as Summary) ?? null;
  }

  addChild(child: any) {
    super.addChild(child);
    this._syncContent();
  }

  insertChild(child: any, atIndex: number) {
    super.insertChild(child, atIndex);
    this._syncContent();
  }

  removeChild(child: any) {
    super.removeChild(child);
    if (hiddenByDetails.has(child)) showContent(child);
    this._syncContent();
  }

  onLoaded() {
    super.onLoaded();
    if (this.name) detailsGroup(this.name).add(this);
  }

  private _removeToggleListener: (() => void) | undefined;

  initNativeView() {
    super.initNativeView();
    if (!NATIVE_DETAILS) return;
    const native = nativeOf(this);
    if (!native) return;
    setNativeRole(native, DetailsRole.Details);
    setNativeOpen(native, !!this.open);
    const ref = new WeakRef(this);
    this._removeToggleListener = onNativeToggle(native, () => {
      const owner = ref.deref();
      const ownerNative = nativeOf(owner);
      if (owner && ownerNative) owner.open = isNativeOpen(ownerNative) ? true : undefined;
    });
  }

  disposeNativeView() {
    this._removeToggleListener?.();
    this._removeToggleListener = undefined;
    super.disposeNativeView();
  }

  onUnloaded() {
    if (this.name) detailsGroup(this.name).delete(this);
    super.onUnloaded();
  }

  /** Hides everything but the summary while closed, as the details' content slot does. */
  _syncContent() {
    if (NATIVE_DETAILS) return;
    const summary: unknown = this.summary;
    for (const child of this._children) {
      if (!(child instanceof ViewBase)) continue;
      if (this.open || child === summary) {
        if (hiddenByDetails.has(child)) showContent(child);
      } else if (!hiddenByDetails.has(child)) {
        hiddenByDetails.add(child);
        (child.style as any).display = 'none';
      }
    }
  }

  _onOpenChanged(oldValue: boolean, newValue: boolean) {
    if (oldValue === newValue) return;
    if (newValue) {
      this.addPseudoClass('open');
      if (this.name) {
        for (const other of detailsGroup(this.name)) {
          if (other !== this && other.open) other.open = undefined;
        }
      }
    } else {
      this.deletePseudoClass('open');
    }
    if (NATIVE_DETAILS) {
      const native = nativeOf(this);
      if (native) setNativeOpen(native, newValue);
    }
    this._syncContent();
    this.notify({ eventName: 'toggle', object: this, oldState: oldValue ? 'open' : 'closed', newState: newValue ? 'open' : 'closed' } as never);
  }

  _onNameChanged(oldValue: string, newValue: string) {
    if (!this.isLoaded) return;
    if (oldValue) detailsGroup(oldValue).delete(this);
    if (newValue) detailsGroup(newValue).add(this);
  }
}

/** `<summary>`: a tap opens or closes the `<details>` it heads. */
@CSSType('summary')
export class Summary extends BlockElement {
  _defaultTabIndex(): number {
    return 0;
  }

  constructor() {
    super();
    // The native view handles the tap itself.
    if (!NATIVE_DETAILS) this.on('tap', () => this._activate());
  }

  initNativeView() {
    super.initNativeView();
    const native = NATIVE_DETAILS ? nativeOf(this) : null;
    if (native) setNativeRole(native, DetailsRole.Summary);
  }

  /** What a tap does: opens or closes the `<details>` this is the summary of. */
  _activate() {
    const details: unknown = this.parent;
    if (details instanceof Details && details.summary === this) details.open = details.open ? undefined : true;
  }

  _clickAction() {
    if (NATIVE_DETAILS) this._activate();
  }
}

const hiddenByDetails = new WeakSet<ViewBase>();

function showContent(child: ViewBase) {
  hiddenByDetails.delete(child);
  (child.style as any).display = unsetValue;
}

const detailsGroups = new Map<string, Set<Details>>();

function detailsGroup(name: string): Set<Details> {
  let group = detailsGroups.get(name);
  if (!group) {
    group = new Set();
    detailsGroups.set(name, group);
  }
  return group;
}

// `open` is a boolean attribute: present (even as "") means open. Closed is `undefined`, an
// absent attribute, because core's `[open]` matches any value that isn't null or undefined.
export const detailsOpenProperty = new Property<any, boolean>({
  name: 'open',
  defaultValue: undefined,
  valueConverter: (value: any) => (value === '' || (value !== 'false' && !!value) ? true : undefined),
  valueChanged: (target: Details, oldValue, newValue) => {
    target._onOpenChanged(!!oldValue, !!newValue);
    // The converter only sees strings: `open = false` from code is made absent here.
    if (newValue !== true && newValue !== undefined) target.open = undefined;
  },
});
detailsOpenProperty.register(Details);

export const detailsNameProperty = new Property<any, string>({
  name: 'name',
  defaultValue: '',
  valueChanged: (target: Details, oldValue, newValue) => target._onNameChanged(oldValue, newValue),
});
detailsNameProperty.register(Details);

@CSSType('hgroup')
export class Hgroup extends BlockElement {}

@CSSType('dl')
export class Dl extends BlockElement {
  constructor() {
    super();
    applyUaCss(this, { 'margin-block-start': 16, 'margin-block-end': 16 });
  }
}

@CSSType('dt')
export class Dt extends BlockElement {}

@CSSType('dd')
export class Dd extends BlockElement {
  constructor() {
    super();
    // Browser UA default: `margin-inline-start: 40px`.
    applyUaCss(this, { 'margin-inline-start': 40 });
  }
}

@CSSType('form')
export class Form extends BlockElement {
  /** Submits without checking the controls first. */
  declare noValidate: boolean;
  private _submitting = false;

  // `returnPress` is what the React renderer listens for with `onSubmit`.
  public addEventListener(arg: string, callback: any, thisArg?: any, once?: boolean) {
    super.addEventListener(arg === 'returnPress' ? 'submit' : arg, callback, thisArg, once);
  }

  public removeEventListener(arg: string, callback?: any, thisArg?: any) {
    super.removeEventListener(arg === 'returnPress' ? 'submit' : arg, callback, thisArg);
  }

  /** The form's inputs, text areas, selects and buttons, in document order. */
  get elements(): any[] {
    return controlsOf(this);
  }

  /** Checks the controls and raises `submit`, as a click on `submitter` does. */
  requestSubmit(submitter?: any): void {
    if (this._submitting) return;
    this._submitting = true;
    try {
      if (!this.noValidate && !submitter?.formNoValidate && !this.reportValidity()) return;
      fireEvent(this, 'submit', { submitter: submitter ?? null }, { cancelable: true });
    } finally {
      this._submitting = false;
    }
  }

  /** Raises `reset`, then puts every control back to its initial value. */
  reset(): void {
    if (fireEvent(this, 'reset', {}, { cancelable: true }).defaultPrevented) return;
    controlsOf(this).forEach(resetControl);
  }

  checkValidity(): boolean {
    return validateForm(this, false);
  }

  /** Also focuses the first control that fails. */
  reportValidity(): boolean {
    return validateForm(this, true);
  }

  /** The `[name, value]` pairs a submission sends: named controls that are enabled and, for check boxes and radios, checked. */
  entries(submitter?: any): [string, string][] {
    return entriesOf(this, submitter);
  }
}
Form.prototype[formPart_] = 'form';
defineAttribute(Form, 'noValidate', false, flag);

@CSSType('fieldset')
export class Fieldset extends BlockElement {
  /** Disables the controls inside, except those in its `<legend>`. */
  declare disabled: boolean;

  _attributeChanged() {
    fieldsetDisabled(this);
  }
}
Fieldset.prototype[formPart_] = 'fieldset';
defineAttribute(Fieldset, 'disabled', false, flag);

@CSSType('legend')
export class Legend extends BlockElement {}
Legend.prototype[formPart_] = 'legend';

const spanOf = (value: any): number => Math.max(1, parseInt(value, 10) || 1);

/** `<table>`: `display: table`, with 2px between its cells and their content centred in them. */
@CSSType('table')
export class Table extends BlockElement {
  constructor() {
    super();
    applyUaCss(this, { display: 'table', 'border-spacing': 2 });
    (this as any)._styleHelper?.centerCells();
  }
}

@CSSType('caption')
export class Caption extends BlockElement {
  constructor() {
    super();
    applyUaCss(this, { display: 'table-caption', 'text-align': 'center' });
  }
}

@CSSType('thead')
export class Thead extends BlockElement {
  constructor() {
    super();
    applyUaCss(this, { display: 'table-header-group' });
  }
}

@CSSType('tbody')
export class Tbody extends BlockElement {
  constructor() {
    super();
    applyUaCss(this, { display: 'table-row-group' });
  }
}

@CSSType('tfoot')
export class Tfoot extends BlockElement {
  constructor() {
    super();
    applyUaCss(this, { display: 'table-footer-group' });
  }
}

@CSSType('tr')
export class Tr extends BlockElement {
  constructor() {
    super();
    applyUaCss(this, { display: 'table-row' });
  }
}

const CELL_STYLE = { display: 'table-cell', 'padding-top': 1, 'padding-right': 1, 'padding-bottom': 1, 'padding-left': 1 };

class TableCell extends BlockElement {
  /** How many columns the cell takes. */
  declare colSpan: number;
  /** How many rows the cell takes; 0 is all that are left in its `<tbody>`. */
  declare rowSpan: number;

  constructor(style: Record<string, string | number>) {
    super();
    applyUaCss(this, style);
  }

  _attributeChanged() {
    (this as any)._styleHelper?.setCellSpan(this.colSpan, this.rowSpan);
  }
}
defineAttribute(TableCell, 'colSpan', 1, spanOf);
defineAttribute(TableCell, 'rowSpan', 1, (value) => (parseInt(value, 10) === 0 ? 0 : spanOf(value)));

@CSSType('td')
export class Td extends TableCell {
  constructor() {
    super(CELL_STYLE);
  }
}

@CSSType('th')
export class Th extends TableCell {
  constructor() {
    super({ ...CELL_STYLE, 'text-align': 'center', 'font-weight': 'bold' });
  }
}

class TableColumns extends BlockElement {
  /** How many columns it stands for. */
  declare span: number;

  _attributeChanged() {
    (this as any)._styleHelper?.setCellSpan(this.span, 1);
  }
}
defineAttribute(TableColumns, 'span', 1, spanOf);

/** `<col>`: gives its columns a width and a background. */
@CSSType('col')
export class Col extends TableColumns {
  constructor() {
    super();
    applyUaCss(this, { display: 'table-column' });
  }
}

@CSSType('colgroup')
export class Colgroup extends TableColumns {
  constructor() {
    super();
    applyUaCss(this, { display: 'table-column-group' });
  }
}

@CSSType('picture')
export class Picture extends BlockElement {}

@CSSType('hr')
export class Hr extends BlockElement {
  constructor() {
    super();
    // A browser draws `<hr>` as an inset-bordered box: `margin: 0.5em auto`,
    // 1px border. Mason has no `border-style: inset`, so a plain 1px top border
    // is the closest honest approximation.
    applyUaCss(this, {
      'margin-block-start': 8,
      'margin-block-end': 8,
      'border-top-width': 1,
      'border-top-style': 'solid',
      height: 0,
    });
  }
}

/**
 * Phrasing elements. All of these previously resolved to a bare `Span` with no
 * visual difference at all — `<del>` looked identical to its surrounding text.
 */
class PhrasingElement extends Text {
  constructor() {
    // @ts-ignore
    super(TextType.Span);
  }
}

/** A `::before` or `::after`. */
class GeneratedElement extends PhrasingElement {
  private _text: string | null = null;
  private _outerScope: any;

  constructor(private _slot: GeneratedSlot) {
    super();
    (this as any)[generated_] = true;
    this.cssType = _slot;
    (this.style as any).userSelect = 'none';
  }

  [contentProperty.setNative](value: string) {
    const text = generatedText(value, this.parent);
    this._text = text;
    if (text !== null) this.textContent = text;
    (this.parent as any)?._placeGenerated(this, text !== null);
  }

  _inheritStyleScope(scope: any) {
    if (this._outerScope === scope) return;
    this._outerScope = scope;
    super._inheritStyleScope(generatedScope(scope, this._slot));
  }

  // Without content it stays out of the native tree, which core only does for a root.
  _setupUI(context?: any, atIndex?: number, parentIsLoaded?: boolean) {
    const self = this as any;
    const hidden = this._text === null;
    if (hidden) self._isRootView = true;
    super._setupUI(context, atIndex, parentIsLoaded);
    if (hidden) self._isRootView = false;
  }
}
setGeneratedElement((slot) => new GeneratedElement(slot));

@CSSType('small')
export class Small extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'font-size': '0.8em' });
  }
}

@CSSType('mark')
export class Mark extends PhrasingElement {
  constructor() {
    super();
    // The system colours Mark / MarkText resolve to these in browsers.
    applyUaCss(this, { 'background-color': '#ffff00', color: '#000000' });
  }
}

@CSSType('sub')
export class Sub extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'font-size': '0.75em', 'vertical-align': 'sub' });
  }
}

@CSSType('sup')
export class Sup extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'font-size': '0.75em', 'vertical-align': 'super' });
  }
}

@CSSType('u')
export class U extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'text-decoration': 'underline' });
  }
}

@CSSType('ins')
export class Ins extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'text-decoration': 'underline' });
  }
}

@CSSType('s')
export class S extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'text-decoration': 'line-through' });
  }
}

@CSSType('del')
export class Del extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'text-decoration': 'line-through' });
  }
}

@CSSType('abbr')
export class Abbr extends PhrasingElement {}

@CSSType('cite')
export class Cite extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'font-style': 'italic' });
  }
}

@CSSType('dfn')
export class Dfn extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'font-style': 'italic' });
  }
}

@CSSType('q')
export class Q extends PhrasingElement {}

@CSSType('kbd')
export class Kbd extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'font-family': 'monospace', 'font-size': '0.9em' });
  }
}

@CSSType('samp')
export class Samp extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'font-family': 'monospace' });
  }
}

@CSSType('var')
export class Var extends PhrasingElement {
  constructor() {
    super();
    applyUaCss(this, { 'font-style': 'italic' });
  }
}

@CSSType('time')
export class Time extends PhrasingElement {}

@CSSType('label')
export class Label extends PhrasingElement {
  /** The id of the control the label is for; without it, the first one inside the label. */
  declare htmlFor: string;

  /** The control the label is for. */
  get control(): any {
    return labelledControl(this);
  }

  _attributeChanged() {
    if (this.isLoaded) connectLabel(this);
  }

  onLoaded() {
    super.onLoaded();
    connectLabel(this);
  }

  onUnloaded() {
    disconnectLabel(this);
    super.onUnloaded();
  }
}
(Label.prototype as any)[formPart_] = 'label';
defineAttribute(Label, 'htmlFor', '', String);
Object.defineProperty(Label.prototype, 'for', Object.getOwnPropertyDescriptor(Label.prototype, 'htmlFor'));

@CSSType('output')
export class Output extends PhrasingElement {
  get value(): string {
    return textOf(this);
  }

  set value(value: string) {
    this.textContent = value;
  }
}

@CSSType('bdi')
export class Bdi extends PhrasingElement {}

@CSSType('bdo')
export class Bdo extends PhrasingElement {}

/**
 * `<link>` — pure document metadata (stylesheet/preload/icon/etc.). Like a
 * browser, it never renders anything; registered mainly so a host framework's
 * `<head>` management or feature-detection probes don't throw creating one.
 */
@CSSType('link')
export class Link extends BlockElement {
  constructor() {
    super();
    applyUaCss(this, { display: 'none' });
  }
}

const SECTIONING = new Set(['article', 'aside', 'main', 'nav', 'section']);

function insideSection(view: any): boolean {
  for (let at = view.parent; at; at = at.parent) if (SECTIONING.has(at.cssType)) return true;
  return false;
}

type TagRole = string | ((view: any) => string | undefined);

function giveRole(Cls: any, role: TagRole, level?: number): void {
  Cls.prototype._hasAriaDefaults = true;
  Cls.prototype._ariaDefault = function (attribute: string): string | undefined {
    if (attribute === 'aria-level') return level && String(level);
    return attribute !== 'role' ? undefined : typeof role === 'string' ? role : role(this);
  };
}

[H1, H2, H3, H4, H5, H6].forEach((Heading, i) => giveRole(Heading, 'heading', i + 1));
giveRole(Nav, 'navigation');
giveRole(Main, 'main');
giveRole(Aside, 'complementary');
giveRole(Article, 'article');
giveRole(Ul, 'list');
giveRole(Ol, 'list');
giveRole(Figure, 'figure');
giveRole(Blockquote, 'blockquote');
giveRole(Table, 'table');
giveRole(Caption, 'caption');
[Thead, Tbody, Tfoot].forEach((Group) => giveRole(Group, 'rowgroup'));
giveRole(Tr, 'row');
giveRole(Td, 'cell');
giveRole(Th, 'columnheader');
// These two are landmarks only for the page, and a section only when it has a name.
giveRole(Header, (view) => (insideSection(view) ? undefined : 'banner'));
giveRole(Footer, (view) => (insideSection(view) ? undefined : 'contentinfo'));
giveRole(Section, (view) => (view.ariaLabel ? 'region' : undefined));

export { OptGroup, Option, Select } from './select';
