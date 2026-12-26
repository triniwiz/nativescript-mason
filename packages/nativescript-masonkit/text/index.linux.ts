import { TextBase, UA_FONT_SCALE } from '../common';
import { Style } from '../style';
import { Tree } from '../tree';
import { style_, isText_, isMasonView_, native_, uaFontScale_, windowsFontSource_ } from '../symbols';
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
  [uaFontScale_]: any;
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
    if (tag === 'code' || tag === 'pre') {
      this._view.SetFontFamily('monospace');
      (this as any)[windowsFontSource_] = 'monospace';
    }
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
