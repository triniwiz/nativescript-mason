import { beforeAll, describe, expect, it, vi } from 'vitest';
import { unsetValue } from '@nativescript/core/ui/core/properties';
import { fontWeightProperty } from '@nativescript/core/ui/styling/style-properties';
import { styleUnderTest } from '../../tools/testing/mason-test-kit/style-under-test';
import { styleKey } from '../../tools/testing/mason-test-kit/style-keys';
import { style_ } from './symbols';
import { ViewBase } from './common';
import { Button } from './button';
import { Input } from './input';
import { Div, H1, P } from './web';

// Core's Style calls NativeScript's WeakRef.get(); Node's only has deref().
const weakRef = WeakRef.prototype as any;
weakRef.get ??= function (this: WeakRef<object>) {
  return this.deref();
};

beforeAll(() => {
  vi.spyOn(ViewBase, 'preflight', 'get').mockReturnValue(false);
});

const BOLD = 700;

// What the native constructor leaves in a new element's style.
function seed(view: any, under: ReturnType<typeof styleUnderTest>) {
  if (!(view instanceof H1)) return;
  under.view.setInt8(styleKey('MARGIN_TOP_TYPE'), 1);
  under.view.setFloat32(styleKey('MARGIN_TOP_VALUE'), 21, true);
  under.view.setInt32(styleKey('FONT_WEIGHT'), BOLD, true);
  under.view.setInt8(styleKey('FONT_WEIGHT_STATE'), 1);
}

for (const element of [P, H1, Div, Button, Input] as any[]) {
  Object.defineProperty(element.prototype, '_styleHelper', {
    get(this: any) {
      if (!this[style_]) {
        const under = styleUnderTest();
        (under.style as any).view_ = this;
        seed(this, under);
        this[style_] = under.style;
      }
      return this[style_];
    },
  });
}

function make(element: new () => any) {
  const view = new element();
  // As once loaded: core applies native values right away.
  view._suspendNativeUpdatesCount = 0;
  const bytes = () => Array.from(view._styleHelper.u8View as Uint8Array);
  return { view, bytes, weight: () => view._styleHelper.style_view.getInt32(styleKey('FONT_WEIGHT'), true) };
}

// prettier-ignore
const VALUES: Record<string, string> = {
  'flex-direction': 'column', 'flex-wrap': 'wrap', order: '3', 'flex-grow': '2', 'flex-shrink': '3', 'flex-basis': '40px',
  'align-items': 'center', 'align-self': 'center', 'align-content': 'center', 'justify-content': 'center', 'justify-items': 'center', 'justify-self': 'center',
  top: '3px', right: '3px', bottom: '3px', left: '3px', width: '50px', height: '50px', 'min-width': '5px', 'min-height': '5px', 'max-width': '500px', 'max-height': '500px',
  'margin-top': '3px', 'margin-left': '3px', 'padding-right': '3px', 'padding-bottom': '3px', 'row-gap': '3px', 'column-gap': '3px', 'aspect-ratio': '2',
  'box-sizing': 'content-box', 'overflow-x': 'scroll', 'overflow-y': 'hidden', float: 'left', clear: 'both', 'object-fit': 'cover', 'vertical-align': 'top', 'z-index': '5', display: 'flex', position: 'absolute',
  'font-size': '30px', 'font-weight': '300', 'font-style': 'italic', color: 'green', 'text-align': 'right', 'line-height': '40px', 'letter-spacing': '3px',
  'text-transform': 'uppercase', 'white-space': 'nowrap', 'text-overflow': 'ellipsis', hyphens: 'auto', 'line-clamp': '2', 'writing-mode': 'vertical-rl', 'text-orientation': 'upright',
};

describe('a property no rule sets any more', () => {
  it.each(Object.keys(VALUES))('%s goes back to the default', (name) => {
    for (const element of [P, H1, Div]) {
      const { view, bytes } = make(element);
      const before = bytes();
      view.style[`css:${name}`] = VALUES[name];
      expect(bytes()).not.toEqual(before);
      view.style[`css:${name}`] = unsetValue;
      expect(bytes()).toEqual(before);
    }
  });

  it("keeps an element's own text style over an inherited one", () => {
    const heading = make(H1);
    const text = make(P);
    for (const { view } of [heading, text]) (fontWeightProperty as any).setInheritedValue.call(view.style, '300');
    expect(heading.weight()).toBe(BOLD);
    expect(text.weight()).toBe(300);
  });
});

describe('the color of a form control', () => {
  const colorOf = ({ view }: any) => {
    const buffer = view._styleHelper.style_view as DataView;
    return [buffer.getInt8(styleKey('FONT_COLOR_STATE')), buffer.getUint32(styleKey('FONT_COLOR'), true)];
  };

  it('tells what the control inherits from what its CSS sets', () => {
    const [root, field] = [make(Div), make(Input)];
    root.view.addChild(field.view);
    root.view.style.color = 'white';
    expect(colorOf(field)).toEqual([2, 0xffffffff]);
    field.view.style['css:color'] = 'red';
    expect(colorOf(field)).toEqual([1, 0xffff0000]);
    field.view.style['css:color'] = unsetValue;
    expect(colorOf(field)).toEqual([2, 0xffffffff]);
  });

  it('is its own in a button and the elements inside it', () => {
    const [root, button, inside] = [make(Div), make(Button), make(P)];
    root.view.addChild(button.view);
    button.view.addChild(inside.view);
    root.view.style.color = 'white';
    expect([button, inside].map((e) => colorOf(e)[0])).toEqual([0, 0]);
    button.view.style['css:color'] = 'red';
    expect([button, inside].map(colorOf)).toEqual([
      [1, 0xffff0000],
      [1, 0xffff0000],
    ]);
    button.view.style['css:color'] = unsetValue;
    expect([button, inside].map((e) => colorOf(e)[0])).toEqual([0, 0]);
  });
});
