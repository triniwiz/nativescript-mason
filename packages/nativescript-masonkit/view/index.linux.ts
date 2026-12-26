import { CSSType } from '@nativescript/core';
import { ViewBase } from '../common';
import { Style } from '../style';
import { Tree } from '../tree';
import { isMasonView_, native_, style_ } from '../symbols';
import type * as Native from '../native.linux';

@CSSType('View')
export class View extends ViewBase {
  [style_];
  nativeViewProtected: Native.View;

  constructor() {
    super();
    this[isMasonView_] = true;
  }

  get _view(): Native.View {
    if (!this[native_]) {
      this[native_] = Tree.instance.createView() as never;
    }
    return this[native_] as never as Native.View;
  }

  get _styleHelper(): Style {
    if (this[style_] === undefined) {
      this[style_] = Style.fromView(this as never, this._view);
    }
    return this[style_];
  }

  _inBatch = false;

  createNativeView() {
    return this._view;
  }

  // eslint-disable-next-line @typescript-eslint/ban-ts-comment
  // @ts-ignore
  get linux() {
    return this._view;
  }
}
