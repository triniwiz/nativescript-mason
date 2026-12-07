import { describe, expect, it, vi } from 'vitest';
import { colorProperty, marginTopProperty } from '@nativescript/core/ui/styling/style-properties';
import { applyInlineStyle, ViewBase } from './common';
import { inlineNative_ } from './symbols';

const setColor = (ViewBase.prototype as any)[colorProperty.setNative];
const setMarginTop = (ViewBase.prototype as any)[marginTopProperty.setNative];

// core's ValueSource
const INHERITED = 1;
const CSS = 2;
const LOCAL = 3;

function host(rest: [string, string][] | null) {
  const helper: any = { applyInlineDeclarations: vi.fn(() => rest), color: undefined, marginTop: undefined };
  const view: any = { _styleHelper: helper, setInlineStyle: vi.fn() };
  // core's setter: records a local value, then calls the view's handler.
  view.style = {
    set color(value: unknown) {
      this[colorProperty.sourceKey] = LOCAL;
      this.colorValue = value;
      setColor.call(view, value);
    },
  };
  return { view, helper };
}

describe('style attributes mason-core applies', () => {
  it('guards what it wrote, hands core the inherited values and the rest', () => {
    const { view, helper } = host([['background-color', 'red']]);
    applyInlineStyle(view, 'margin: 4px 8px; color: green !important; background-color: red');
    expect([...view[inlineNative_]]).toEqual(['margin', 'margin-top', 'margin-right', 'margin-bottom', 'margin-left', 'color']);
    expect(view.style.colorValue).toBe('green');
    expect(helper.color).toBeUndefined();
    expect(view.setInlineStyle).toHaveBeenCalledWith('background-color:red');
  });

  it('skips core values below the attribute until the app sets its own', () => {
    const { view, helper } = host([]);
    applyInlineStyle(view, 'margin-top: 4px');
    for (const source of [0, INHERITED, CSS]) {
      view.style[marginTopProperty.sourceKey] = source;
      setMarginTop.call(view, 16);
      expect(helper.marginTop).toBeUndefined();
    }
    view.style[marginTopProperty.sourceKey] = LOCAL;
    setMarginTop.call(view, 2);
    expect(helper.marginTop).toBeDefined();
    expect(view[inlineNative_].has('margin-top')).toBe(false);
    expect(view.setInlineStyle).not.toHaveBeenCalled();
  });

  it('leaves the whole attribute to core without a native view', () => {
    const { view } = host(null);
    applyInlineStyle(view, 'color: red');
    expect(view.setInlineStyle).toHaveBeenCalledWith('color: red');
    expect(view[inlineNative_]).toBeUndefined();
  });
});
