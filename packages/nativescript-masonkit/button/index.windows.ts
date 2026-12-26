import { CSSType, GestureTypes } from '@nativescript/core';
import { isEnabledProperty } from '@nativescript/core/ui/core/view';
import { ButtonBase, ViewBase } from '../common';
import { Style } from '../style';
import { applyUaCss, BUTTON_STYLE } from '../ua-styles';
import { Tree } from '../tree';
import { style_, isText_, isMasonView_, native_ } from '../symbols';
import { masonDelegate, masonEngine } from '../panel-helpers';
import { XAML_NS } from '../winui';

// Buttons don't inherit the font size.
const UA_STYLE = { ...BUTTON_STYLE, 'font-size': '16px' };

@CSSType('Button')
export class Button extends ButtonBase {
  [style_];
  _inBatch = false;
  constructor() {
    super();
    this[isText_] = true;
    this[isMasonView_] = true;
    if (!ViewBase.preflight) applyUaCss(this, UA_STYLE);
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

  get _styleHelper(): Style {
    if (this[style_] === undefined) {
      this[style_] = Style.fromView(this as never, this._view);
    }
    return this[style_];
  }

  createNativeView() {
    return this._view;
  }

  [isEnabledProperty.setNative](value: boolean) {
    masonEngine().SetDisabled?.(this._view, !value);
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
}
