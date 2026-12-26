import { CSSType } from '@nativescript/core';
import { ViewBase } from '../common';
import { Style } from '../style';
import { Tree } from '../tree';
import { isMasonView_, native_, style_ } from '../symbols';
import { createScroller, rootNativeView } from './scroller';

@CSSType('Scroll')
export class Scroll extends ViewBase {
  [style_];

  constructor() {
    super();
    this[isMasonView_] = true;
  }

  /** `<scroll>` treats default `visible` Y overflow as `auto`; HTML block elements opt out. */
  get _visibleOverflowScrolls(): boolean {
    return true;
  }

  get _view(): NativeScript.Mason.View {
    if (!this[native_]) {
      this[native_] = Tree.instance.createScrollView() as never;
    }
    return this[native_] as never as NativeScript.Mason.View;
  }

  // @ts-ignore
  get windows() {
    return this._view;
  }

  get _styleHelper(): Style {
    if (this[style_] === undefined) {
      this[style_] = Style.fromView(this as never, this._view);
    }
    return this[style_];
  }

  createNativeView() {
    // Plain block elements (div/section/etc.) keep default `visible` overflow neither
    // scrolling nor clipping, like a browser: skip the ScrollViewer (which always clips
    // its viewport) and hand back the Mason content view directly.
    if (!this._visibleOverflowScrolls) {
      return rootNativeView(this._view, this.parent);
    }
    return createScroller(this._view);
  }
}
