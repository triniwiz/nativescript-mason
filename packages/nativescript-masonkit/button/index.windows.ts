import { CSSType, GestureTypes } from '@nativescript/core';
import { ButtonBase, textContentProperty } from '../common';
import { Style } from '../style';
import { Tree } from '../tree';
import { style_, isText_, isMasonView_, native_, runMember_ } from '../symbols';
import { masonDelegate, removeNativeChild } from '../panel-helpers';
import { XAML_NS } from '../winui';

@CSSType('Button')
export class Button extends ButtonBase {
  [style_];
  _inBatch = false;
  constructor() {
    super();
    this[isText_] = true;
    this[isMasonView_] = true;
  }

  get _view(): NativeScript.Mason.Text {
    if (!this[native_]) {
      this[native_] = Tree.instance.createButtonView() as never;
    }
    return this[native_] as never as NativeScript.Mason.Text;
  }

  // @ts-ignore
  get windows() {
    return this._view;
  }

  /**
   * As on the web: a negative tabIndex keeps the button out of keyboard/gamepad focus (XAML
   * TabStop). Games that read the pad themselves use it so XAML doesn't also move focus.
   */
  get tabIndex(): number {
    return this._view.TabStop ? 0 : -1;
  }
  set tabIndex(value: number) {
    this._view.TabStop = !(Number(value) < 0);
  }

  get _styleHelper(): Style {
    if (this[style_] === undefined) {
      this[style_] = Style.fromView(this as never, this._view);
    }
    return this[style_];
  }

  createNativeView() {
    return this._view;
  }

  private _invoked: unknown;

  initNativeView() {
    super.initNativeView();
    const ref = new WeakRef(this);
    this._invoked = masonDelegate(`${XAML_NS}.RoutedEventHandler`, () => ref.deref()?._dispatchTap());
    // @ts-ignore
    this._view.Invoked = this._invoked;
  }

  disposeNativeView() {
    if (this._invoked) {
      // @ts-ignore
      this._view.Invoked = null;
      this._invoked = null;
    }
    super.disposeNativeView();
  }

  // Enter, Space and a screen reader's Invoke reach tap listeners as a pointer tap does.
  private _dispatchTap() {
    const args = {
      type: GestureTypes.tap,
      view: this,
      ios: undefined,
      android: undefined,
      object: this,
      eventName: 'tap',
      getPointerCount: () => 1,
      getX: () => 0,
      getY: () => 0,
    };
    for (const observer of this.getGestureObservers(GestureTypes.tap) ?? []) {
      observer.callback?.call(observer.context, args);
    }
  }

  // Like Text, nested text elements render inside the label's runs.
  // @ts-ignore
  public _addViewToNativeVisualTree(child: any, atIndex = -1): boolean {
    if (child?.[isText_] && child._view && !child._view.IsButton) {
      this._view.SetInlineText(child._view, this._windowsNativeIndexOf(child, atIndex));
      child._isMasonChild = true;
      return true;
    }
    if (!(child?.[isMasonView_] ? child._view : child?.nativeViewProtected)) return super._addViewToNativeVisualTree(child, atIndex);
    this._view.SetInlineBox(child.nativeViewProtected ?? child._view, this._windowsNativeIndexOf(child, atIndex));
    child[runMember_] = 'box';
    child._isMasonChild = true;
    this._masonAdoptForeign(child);
    return true;
  }

  // @ts-ignore
  public _removeViewFromNativeVisualTree(child: any): void {
    if (child?.[isText_] && child._view && !child._view.IsButton) {
      this._view.RemoveInlineText(child._view);
      child._isMasonChild = false;
    } else if (child?.[runMember_] === 'box') {
      this._view.RemoveInlineBox(child.nativeViewProtected ?? child._view);
      child[runMember_] = undefined;
      child._isMasonChild = false;
    } else {
      removeNativeChild(this._view, child);
    }
    super._removeViewFromNativeVisualTree(child);
  }

  [textContentProperty.setNative](value) {
    const nativeView = this._view;
    if (nativeView) {
      nativeView.Content = value ?? '';
    }
  }
}
