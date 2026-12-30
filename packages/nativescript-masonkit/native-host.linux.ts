import { Utils, View } from '@nativescript/core';
import { ensureGtk } from '@nativescript/core/application/window-helper';
import { isMasonView_ } from './symbols';

export { viewForWidget } from '@nativescript/core/ui/core/view/gtk-layout';

export function hold(object: interop.Pointer): void {
  g_object_ref(object as any);
}

export function release(object: interop.Pointer): void {
  g_object_unref(object as any);
}

/** A GtkWidget keeps its own Mason leaf. */
export function holdView(_view: interop.Pointer): void {}

let isReady = false;

/** nativescript-vue mounts the root before Application.run initializes GTK. */
export function prepare(): void {
  if (isReady) return;
  ensureGtk();
  isReady = true;
}

let isSettling = false;

function settle(work: () => void): void {
  const nested = isSettling;
  isSettling = true;
  try {
    work();
  } finally {
    isSettling = nested;
  }
}

export function measureView(view: any, widthSpec: number, heightSpec: number): void {
  settle(() => View.measureChild(view.parent, view, widthSpec, heightSpec));
}

export function layoutView(view: any, x: number, y: number, width: number, height: number): void {
  settle(() => {
    View.measureChild(view.parent, view, Utils.layout.makeMeasureSpec(width, Utils.layout.EXACTLY), Utils.layout.makeMeasureSpec(height, Utils.layout.EXACTLY));
    view.layout(x, y, x + width, y + height, false);
  });
}

// Mason keeps the size it measured until it's told the view may have another.
const requestLayout = View.prototype.requestLayout;
View.prototype.requestLayout = function (this: any) {
  requestLayout.call(this);
  const widget = this.nativeViewProtected;
  if (!isSettling && widget && !this[isMasonView_] && this.parent?.[isMasonView_]) mason_gtk_invalidate_foreign(widget);
};

export function bindView(_view: any): void {}

export function unbindView(_view: any): void {}

export function layOutRoot(_view: any, _width: number, _height: number): void {}
