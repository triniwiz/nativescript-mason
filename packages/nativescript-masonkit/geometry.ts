import type { View } from '@nativescript/core/ui/core/view';
import { DOMRect, unionOf } from './dom-rect';
import { masonEngine } from './panel-helpers';
import { flushStyleSyncs } from './style';
import { isMasonView_, native_ } from './symbols';

/** The border box before transforms, from the padding edge of an ancestor, with its sides. */
export interface OffsetBox {
  left: number;
  top: number;
  width: number;
  height: number;
  /** Top, right, bottom, left. */
  border: number[];
  padding: number[];
}

type AnyView = any;

export const nativeOf = (view: AnyView): any => view?.[native_] ?? view?.nativeViewProtected ?? null;

function numbers(text: unknown): number[] {
  return text ? String(text).split(' ').map(Number) : [];
}

// Where Android and Apple leave the numbers of the last read; undefined with a framework that can't.
let shared: Float64Array | null | undefined;

function sharedValues(native: AnyView): Float64Array | null {
  if (shared === undefined) {
    shared = null;
    if (__ANDROID__) {
      const { Geometry } = org.nativescript.mason.masonkit;
      if (typeof Geometry.sharedBuffer === 'function') shared = new Float64Array((ArrayBuffer as any).from(Geometry.sharedBuffer()));
    } else if (__APPLE__ && typeof native.mason_readClientRects === 'function') {
      shared = new Float64Array(interop.bufferFromData(native.mason_geometryBuffer));
    }
  }
  return shared;
}

/** Where the view is in its window, transforms included: a rectangle for each line of an inline element. */
export function clientRects(view: AnyView): DOMRect[] {
  const native = nativeOf(view);
  if (!native) return [];
  flushStyleSyncs();
  const values = __ANDROID__ || __APPLE__ ? sharedValues(native) : null;
  if (values) {
    const count: number = __ANDROID__ ? org.nativescript.mason.masonkit.Geometry.readClientRects(native) : native.mason_readClientRects();
    if (count >= 0) return rectsIn(values, count * 4);
  }
  let text: unknown;
  if (__ANDROID__) text = org.nativescript.mason.masonkit.Geometry.clientRects(native);
  else if (__APPLE__) text = native.mason_clientRects;
  else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) text = masonEngine().ClientRects(native);
  return rectsFrom(text);
}

export function rectsFrom(text: unknown): DOMRect[] {
  const values = numbers(text);
  return rectsIn(values, values.length);
}

function rectsIn(values: ArrayLike<number>, length: number): DOMRect[] {
  const rects: DOMRect[] = [];
  for (let i = 0; i + 3 < length; i += 4) rects.push(new DOMRect(values[i], values[i + 1], values[i + 2], values[i + 3]));
  return rects;
}

export const boundingRect = (view: AnyView): DOMRect => unionOf(clientRects(view));

const NO_SIDES = [0, 0, 0, 0];

export function offsetBox(view: AnyView, ancestor: AnyView = null): OffsetBox {
  const native = nativeOf(view);
  const from = nativeOf(ancestor);
  let v: ArrayLike<number> = [];
  if (native) {
    flushStyleSyncs();
    const values = __ANDROID__ || __APPLE__ ? sharedValues(native) : null;
    let text: unknown;
    if (values) {
      if (__ANDROID__) org.nativescript.mason.masonkit.Geometry.readOffsetBox(native, from);
      else native.mason_readOffsetBox(from);
      v = values;
    } else if (__ANDROID__) text = org.nativescript.mason.masonkit.Geometry.offsetBox(native, from);
    else if (__APPLE__) text = native.mason_offsetBox(from);
    else if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) text = masonEngine().OffsetBox(native, from);
    if (text) v = numbers(text);
  }
  if (v.length < 12) return { left: 0, top: 0, width: 0, height: 0, border: NO_SIDES, padding: NO_SIDES };
  return { left: v[0], top: v[1], width: v[2], height: v[3], border: [v[4], v[5], v[6], v[7]], padding: [v[8], v[9], v[10], v[11]] };
}

// Positioned descendants are placed in these too.
const holdsPositioned = (style: AnyView): boolean => !!style && ((style.position ?? 'static') !== 'static' || !!(style.transform && style.transform !== 'none'));

/** The nearest positioned or transformed ancestor, or the outermost Mason element, which is the page's body. */
export function offsetParentOf(view: AnyView): AnyView {
  const style = view._styleHelper;
  if (!view.parent?.[isMasonView_] || style?.display === 'none' || style?.position === 'fixed') return null;
  for (let at = view.parent; at; at = at.parent) {
    if (!at.parent?.[isMasonView_] || holdsPositioned(at._styleHelper)) return at;
  }
  return null;
}

/** Runs `check` once this turn's layout and events are done. */
export function coalesced(check: () => void): () => void {
  let pending = false;
  return () => {
    if (pending) return;
    pending = true;
    setTimeout(() => {
      pending = false;
      check();
    }, 0);
  };
}

export type Target = View;
