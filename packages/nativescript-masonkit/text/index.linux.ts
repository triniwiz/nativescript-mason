import { TextBase, textContentProperty, windowsMemberKind, UA_FONT_SCALE } from '../common';
import { Style } from '../style';
import { Tree } from '../tree';
import { style_, isText_, isMasonView_, native_, runMember_, uaFontScale_, textNode_, isPlaceholder_ } from '../symbols';
import { masonEngine, removeNativeChild } from '../panel-helpers';
import type * as Native from '../native.linux';

// crates/mason-core/src/utils/ua_defaults.rs as [font size, margin top, bottom, left, right] in CSS
// px, a font size of 0 leaving it inherited. Android and iOS read it over FFI;
// ua-defaults-drift.spec.ts keeps this copy equal.
export const UA_DEFAULTS: Record<string, [number, number, number, number, number]> = {
  p: [0, 16, 16, 0, 0],
  h1: [32, 21.44, 21.44, 0, 0],
  h2: [24, 19.92, 19.92, 0, 0],
  h3: [18.72, 18.72, 18.72, 0, 0],
  h4: [16, 21.28, 21.28, 0, 0],
  h5: [13.28, 22.18, 22.18, 0, 0],
  h6: [10.72, 24.98, 24.98, 0, 0],
  blockquote: [0, 16, 16, 40, 40],
  pre: [0, 16, 16, 0, 0],
};

// By web.ts TextType value.
const TAGS: Record<number, string> = { 1: 'p', 3: 'code', 10: 'li', 4: 'h1', 5: 'h2', 6: 'h3', 7: 'h4', 8: 'h5', 9: 'h6', 11: 'blockquote', 12: 'b', 13: 'pre', 14: 'strong', 15: 'em', 16: 'i' };
const BOLD = new Set(['h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'b', 'strong']);

export class Text extends TextBase {
  [style_];
  _inBatch = false;
  private _type: number;
  constructor(type = 0) {
    super();
    this._type = type;
    this[uaFontScale_] = UA_FONT_SCALE[type];
    this[isText_] = true;
    this[isMasonView_] = true;
    this._applyTagDefaults();
    if (type === 17) this._view.IsLink = true;
  }

  // What TextView.kt sets per TextType, minus display: inline, which the Pango paragraph doesn't lay out.
  private _applyTagDefaults() {
    const tag = TAGS[this._type];
    if (!tag) return;
    const style = this._styleHelper;
    const ua = UA_DEFAULTS[tag];
    if (ua) {
      style.display = 'block';
      // em in the UA stylesheet, so it follows the parent's font size.
      if (ua[0] > 0) style.fontSize = { value: ua[0] / 16, unit: '%' };
      if (!Tree.instance.preflight) {
        // margin-block and margin-inline, so vertical text gets them on its left and right.
        // The block ones are em of the element's own font size.
        const em = ua[0] > 0 ? ua[0] : 16;
        style.setLogicalMarginEm(0, ua[1] / em);
        style.setLogical('margin', 1, ua[4]);
        style.setLogicalMarginEm(2, ua[2] / em);
        style.setLogical('margin', 3, ua[3]);
      }
    }
    if (tag === 'li') {
      style.display = 'block';
      this._view.IsListItem = true;
    }
    if (BOLD.has(tag)) style.fontWeight = 'bold';
    if (tag === 'em' || tag === 'i') style.fontStyle = 'italic';
    if (tag === 'code' || tag === 'pre') this._view.SetFontFamily('monospace');
    if (tag === 'pre') style.whiteSpace = 'pre';
  }

  get _view(): Native.Text {
    if (!this[native_]) {
      this[native_] = Tree.instance.createTextView(null, this._type) as never;
    }
    return this[native_] as never as Native.Text;
  }

  // @ts-ignore
  get linux() {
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

  // Text lays out runs, not child panels: a nested inline text element renders inside this one's
  // runs, and any other element is an inline box placed in the text. As a flex or grid container
  // its children are items instead.
  // @ts-ignore
  public _addViewToNativeVisualTree(child: any, atIndex = -1): boolean {
    if (child?.[isMasonView_] ? child._view : child?.nativeViewProtected) {
      const index = this._windowsNativeIndexOf(child, atIndex);
      if (this._laysOutChildren()) this._hostItem(child, index);
      else this._windowsHost(child, index);
      this._masonAdoptForeign(child);
      return true;
    }
    return super._addViewToNativeVisualTree(child, atIndex);
  }

  // @ts-ignore
  public _removeViewFromNativeVisualTree(child: any): void {
    if (child?.[runMember_]) {
      this._windowsUnhost(child);
    } else if (child?._isMasonChild && !child[isPlaceholder_]) {
      this._unhostItem(child);
    } else {
      removeNativeChild(this._view, child);
    }
    super._removeViewFromNativeVisualTree(child);
  }

  private _laysOutChildren(): boolean {
    const display = this._styleHelper.display;
    return display === 'flex' || display === 'grid' || display === 'inline-flex' || display === 'inline-grid' || display === 'grid-lanes' || display === 'inline-grid-lanes';
  }

  private _hostItem(child: any, index: number) {
    masonEngine().ReparentChild(this._view as never, child.nativeViewProtected ?? child._view, index);
    child._isMasonChild = true;
  }

  private _unhostItem(child: any) {
    masonEngine().RemoveChild(this._view as never, child.nativeViewProtected ?? child._view);
    child._isMasonChild = false;
  }

  // CSS usually sets display after the children are hosted.
  _windowsFlowTypeChanged() {
    // @ts-ignore
    super._windowsFlowTypeChanged();
    const items = this._laysOutChildren();
    for (const child of (this as any)._children as any[]) {
      if (!child?._isMasonChild || child[textNode_] || child[isPlaceholder_]) continue;
      const kind = child[runMember_];
      if (items && (kind === 'text' || kind === 'box')) {
        this._windowsUnhost(child);
        this._hostItem(child, this._windowsNativeIndexOf(child, -1));
      } else if (!items && !kind) {
        this._unhostItem(child);
        this._windowsHost(child, this._windowsNativeIndexOf(child, -1));
      }
    }
  }

  private _windowsHost(child: any, index: number) {
    const kind = windowsMemberKind(child);
    if (kind === 'text') this._view.SetInlineText(child._view, index);
    else this._view.SetInlineBox(child.nativeViewProtected ?? child._view, index);
    child[runMember_] = kind;
    child._isMasonChild = true;
  }

  private _windowsUnhost(child: any) {
    if (child[runMember_] === 'text') this._view.RemoveInlineText(child._view);
    else this._view.RemoveInlineBox(child.nativeViewProtected ?? child._view);
    child[runMember_] = undefined;
    child._isMasonChild = false;
  }

  _windowsRehost(child: any) {
    if (!child[runMember_]) return;
    const index = this._windowsNativeIndexOf(child, -1);
    this._windowsUnhost(child);
    this._windowsHost(child, index);
  }

  [textContentProperty.setNative](value) {
    const nativeView = this._view;
    if (nativeView) {
      nativeView.Content = value ?? '';
    }
  }
}
