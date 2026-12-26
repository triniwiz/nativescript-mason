import { CSSType, GestureTypes } from '@nativescript/core';
import { ButtonBase } from '../common';
import { Style } from '../style';
import { Tree } from '../tree';
import { style_, isText_, isMasonView_, native_ } from '../symbols';
import { masonDelegate } from '../panel-helpers';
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

  _windowsInlineKind(child: any) {
    return child?.[isText_] && child._view && !child._view.IsButton ? 'text' : 'box';
  }

  // @ts-ignore
  public _addViewToNativeVisualTree(child: any, atIndex = -1): boolean {
    if (!(child?.[isMasonView_] ? child._view : child?.nativeViewProtected)) return super._addViewToNativeVisualTree(child, atIndex);
    this._windowsAddContent(child, atIndex);
    return true;
  }

  // @ts-ignore
  public _removeViewFromNativeVisualTree(child: any): void {
    this._windowsRemoveContent(child);
    super._removeViewFromNativeVisualTree(child);
  }
}
