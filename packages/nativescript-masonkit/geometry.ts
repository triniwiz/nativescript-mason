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

/** Where the view is in its window, transforms included: a rectangle for each line of an inline element. */
export function clientRects(view: AnyView): DOMRect[] {
  const native = nativeOf(view);
  if (!native) return [];
  flushStyleSyncs();
  let text: unknown;
  if (__ANDROID__) text = org.nativescript.mason.masonkit.Geometry.clientRects(native);
  else if (__APPLE__) text = native.mason_clientRects;
  else if (__WINDOWS__ || __LINUX__) text = masonEngine().ClientRects(native);
  return rectsFrom(text);
}

export function rectsFrom(text: unknown): DOMRect[] {
  const values = numbers(text);
  const rects: DOMRect[] = [];
  for (let i = 0; i + 3 < values.length; i += 4) rects.push(new DOMRect(values[i], values[i + 1], values[i + 2], values[i + 3]));
  return rects;
}

export const boundingRect = (view: AnyView): DOMRect => unionOf(clientRects(view));

const NO_SIDES = [0, 0, 0, 0];

export function offsetBox(view: AnyView, ancestor: AnyView = null): OffsetBox {
  const native = nativeOf(view);
  const from = nativeOf(ancestor);
  let text: unknown;
  if (native) {
    flushStyleSyncs();
    if (__ANDROID__) text = org.nativescript.mason.masonkit.Geometry.offsetBox(native, from);
    else if (__APPLE__) text = native.mason_offsetBox(from);
    else if (__WINDOWS__ || __LINUX__) text = masonEngine().OffsetBox(native, from);
  }
  const v = numbers(text);
  if (v.length < 12) return { left: 0, top: 0, width: 0, height: 0, border: NO_SIDES, padding: NO_SIDES };
  return { left: v[0], top: v[1], width: v[2], height: v[3], border: v.slice(4, 8), padding: v.slice(8, 12) };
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
