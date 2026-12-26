import type * as NS from '@nativescript/core';
import type { NativeScriptIntrinsicElements } from '@nativescript-community/react';
import type { JSX as ReactJSX, Key, ReactNode, Ref } from 'react';
import type * as Mason from '..';

/** What every listener receives. `target` is the innermost element, `currentTarget` the one with the listener. */
export interface MasonEvent<T = NS.ViewBase> {
  readonly type: string;
  readonly target: any;
  readonly currentTarget: T;
  readonly bubbles: boolean;
  readonly cancelable: boolean;
  readonly defaultPrevented: boolean;
  readonly timeStamp: number;
  preventDefault(): void;
  stopPropagation(): void;
  stopImmediatePropagation(): void;
}

type On<E, T> = (event: Omit<E, 'currentTarget'> & { readonly currentTarget: T }) => void;
type Listener<T> = (event: MasonEvent<T>) => void;

export interface InputEvent {
  readonly type: string;
  readonly target: any;
  /** What was typed; the paths of the chosen files on a file input. */
  readonly data: string | string[] | null;
  readonly inputType: string;
  preventDefault(): void;
  stopPropagation(): void;
  stopImmediatePropagation(): void;
}

/** An input method's edit of a word that isn't finished. */
export interface CompositionEvent {
  readonly type: string;
  readonly target: any;
  readonly data: string;
}

export interface MasonEvents<T> {
  onClick?: Listener<T>;
  /** The same event as `onClick`. */
  onTap?: Listener<T>;
  onPointerDown?: On<Mason.PointerEvent, T>;
  onPointerMove?: On<Mason.PointerEvent, T>;
  onPointerUp?: On<Mason.PointerEvent, T>;
  onPointerCancel?: On<Mason.PointerEvent, T>;
  onPointerOver?: On<Mason.PointerEvent, T>;
  onPointerOut?: On<Mason.PointerEvent, T>;
  onPointerEnter?: On<Mason.PointerEvent, T>;
  onPointerLeave?: On<Mason.PointerEvent, T>;
  onGotPointerCapture?: On<Mason.PointerEvent, T>;
  onLostPointerCapture?: On<Mason.PointerEvent, T>;
  onKeyDown?: On<Mason.KeyboardEvent, T>;
  onKeyUp?: On<Mason.KeyboardEvent, T>;
  onFocus?: On<Mason.FocusEvent, T>;
  onBlur?: On<Mason.FocusEvent, T>;
  onFocusIn?: On<Mason.FocusEvent, T>;
  onFocusOut?: On<Mason.FocusEvent, T>;
  onScroll?: Listener<T>;
  onScrollEnd?: Listener<T>;
  onSelectStart?: Listener<T>;
  onTransitionRun?: (event: Mason.TransitionEvent) => void;
  onTransitionStart?: (event: Mason.TransitionEvent) => void;
  onTransitionEnd?: (event: Mason.TransitionEvent) => void;
  onTransitionCancel?: (event: Mason.TransitionEvent) => void;
  onLoaded?: (event: NS.EventData) => void;
  onUnloaded?: (event: NS.EventData) => void;
  /** Any other event by its NativeScript name: `onLayoutChanged` listens for `layoutChanged`. */
  [event: `on${string}`]: ((event: any) => void) | undefined;
}

export interface ControlProps<T> {
  autoFocus?: boolean;
  /** With every edit, as in React on the web. */
  onChange?: (event: MasonEvent<T> & { readonly value: string }) => void;
  onInput?: On<InputEvent, T>;
  onBeforeInput?: On<InputEvent, T>;
  onCompositionStart?: On<CompositionEvent, T>;
  onCompositionUpdate?: On<CompositionEvent, T>;
  onCompositionEnd?: On<CompositionEvent, T>;
  onInvalid?: Listener<T>;
}

export interface FormProps<T> {
  onSubmit?: (event: MasonEvent<T> & { readonly submitter: any }) => void;
  onReset?: Listener<T>;
}

export interface DetailsProps<T> {
  onToggle?: (event: { readonly object: T; readonly oldState: 'open' | 'closed'; readonly newState: 'open' | 'closed' }) => void;
}

/** `true` for the members that can be assigned. */
type IsWritable<T, K extends keyof T> = (<G>() => G extends { [P in K]: T[P] } ? 1 : 2) extends <G>() => G extends { -readonly [P in K]: T[P] } ? 1 : 2 ? true : false;

/** An attribute's value, or the text an HTML attribute would have. */
type AttributeValue<V> = V | (V extends number ? `${number}` : V extends boolean ? 'true' | 'false' : never);

type Attributes<T> = {
  [K in keyof T as K extends `_${string}` ? never : T[K] extends (...args: any[]) => any ? never : IsWritable<T, K> extends true ? K : never]?: AttributeValue<T[K]>;
};

type StyleValue<V> = V | (string & {}) | number;

/** A `style` object: every CSS property MasonKit knows in camelCase, and custom properties. */
export type MasonStyle = {
  [K in keyof NS.Style as K extends `_${string}` | `${string}Internal` | 'view' | 'viewRef' ? never : NS.Style[K] extends (...args: any[]) => any ? never : K]?: StyleValue<NS.Style[K]>;
} & {
  [variable: `--${string}`]: string | number | undefined;
};

type OwnProps = 'key' | 'ref' | 'children' | 'className' | 'class' | 'style' | 'width' | 'height' | 'parent' | 'bindingContext';

export type MasonProps<T> = Omit<Attributes<T>, OwnProps> &
  MasonEvents<T> & {
    key?: Key | null;
    ref?: Ref<T>;
    children?: ReactNode;
    className?: string;
    class?: string;
    style?: string | MasonStyle;
    width?: number | string;
    height?: number | string;
    htmlFor?: string;
  };

/** Every tag `getMasonKitElements()` lists. */
export interface MasonIntrinsicElements {
  a: MasonProps<Mason.A>;
  abbr: MasonProps<Mason.Abbr>;
  address: MasonProps<Mason.Address>;
  article: MasonProps<Mason.Article>;
  aside: MasonProps<Mason.Aside>;
  b: MasonProps<Mason.B>;
  bdi: MasonProps<Mason.Bdi>;
  bdo: MasonProps<Mason.Bdo>;
  blockquote: MasonProps<Mason.Blockquote>;
  br: MasonProps<Mason.Br>;
  button: MasonProps<Mason.Button>;
  caption: MasonProps<Mason.Caption>;
  cite: MasonProps<Mason.Cite>;
  code: MasonProps<Mason.Code>;
  col: MasonProps<Mason.Col>;
  colgroup: MasonProps<Mason.Colgroup>;
  dd: MasonProps<Mason.Dd>;
  del: MasonProps<Mason.Del>;
  details: MasonProps<Mason.Details> & DetailsProps<Mason.Details>;
  dfn: MasonProps<Mason.Dfn>;
  div: MasonProps<Mason.Div>;
  dl: MasonProps<Mason.Dl>;
  dt: MasonProps<Mason.Dt>;
  em: MasonProps<Mason.Em>;
  fieldset: MasonProps<Mason.Fieldset>;
  figcaption: MasonProps<Mason.Figcaption>;
  figure: MasonProps<Mason.Figure>;
  footer: MasonProps<Mason.Footer>;
  form: MasonProps<Mason.Form> & FormProps<Mason.Form>;
  h1: MasonProps<Mason.H1>;
  h2: MasonProps<Mason.H2>;
  h3: MasonProps<Mason.H3>;
  h4: MasonProps<Mason.H4>;
  h5: MasonProps<Mason.H5>;
  h6: MasonProps<Mason.H6>;
  header: MasonProps<Mason.Header>;
  hgroup: MasonProps<Mason.Hgroup>;
  hr: MasonProps<Mason.Hr>;
  i: MasonProps<Mason.I>;
  img: MasonProps<Mason.Img>;
  input: MasonProps<Mason.Input> & ControlProps<Mason.Input>;
  ins: MasonProps<Mason.Ins>;
  kbd: MasonProps<Mason.Kbd>;
  label: MasonProps<Mason.Label>;
  legend: MasonProps<Mason.Legend>;
  li: MasonProps<Mason.Li>;
  link: MasonProps<Mason.Link>;
  main: MasonProps<Mason.Main>;
  mark: MasonProps<Mason.Mark>;
  nav: MasonProps<Mason.Nav>;
  ol: MasonProps<Mason.Ol>;
  optgroup: MasonProps<Mason.OptGroup>;
  option: MasonProps<Mason.Option>;
  orderedlist: MasonProps<Mason.OrderedList>;
  output: MasonProps<Mason.Output>;
  p: MasonProps<Mason.P>;
  picture: MasonProps<Mason.Picture>;
  pre: MasonProps<Mason.Pre>;
  q: MasonProps<Mason.Q>;
  s: MasonProps<Mason.S>;
  samp: MasonProps<Mason.Samp>;
  scroll: MasonProps<Mason.Scroll>;
  section: MasonProps<Mason.Section>;
  select: MasonProps<Mason.Select> & ControlProps<Mason.Select>;
  small: MasonProps<Mason.Small>;
  span: MasonProps<Mason.Span>;
  strong: MasonProps<Mason.Strong>;
  sub: MasonProps<Mason.Sub>;
  summary: MasonProps<Mason.Summary>;
  sup: MasonProps<Mason.Sup>;
  table: MasonProps<Mason.Table>;
  tbody: MasonProps<Mason.Tbody>;
  td: MasonProps<Mason.Td>;
  text: MasonProps<Mason.Text>;
  textarea: MasonProps<Mason.TextArea> & ControlProps<Mason.TextArea>;
  tfoot: MasonProps<Mason.Tfoot>;
  th: MasonProps<Mason.Th>;
  thead: MasonProps<Mason.Thead>;
  time: MasonProps<Mason.Time>;
  tr: MasonProps<Mason.Tr>;
  u: MasonProps<Mason.U>;
  ul: MasonProps<Mason.Ul>;
  unorderedlist: MasonProps<Mason.UnorderedList>;
  var: MasonProps<Mason.Var>;
  view: MasonProps<Mason.View>;
}

type CoreElements = Omit<NativeScriptIntrinsicElements, keyof MasonIntrinsicElements>;

/** Used through `"jsxImportSource": "@triniwiz/nativescript-masonkit/react"`. */
export namespace JSX {
  type ElementType = ReactJSX.ElementType;
  interface Element extends ReactJSX.Element {}
  interface ElementClass extends ReactJSX.ElementClass {}
  interface ElementAttributesProperty extends ReactJSX.ElementAttributesProperty {}
  interface ElementChildrenAttribute extends ReactJSX.ElementChildrenAttribute {}
  type LibraryManagedAttributes<C, P> = ReactJSX.LibraryManagedAttributes<C, P>;
  interface IntrinsicAttributes extends ReactJSX.IntrinsicAttributes {}
  interface IntrinsicClassAttributes<T> extends ReactJSX.IntrinsicClassAttributes<T> {}
  interface IntrinsicElements extends MasonIntrinsicElements, CoreElements {}
}
