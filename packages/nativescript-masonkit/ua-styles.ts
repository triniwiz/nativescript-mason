import { View } from './view';

type Declarations = Record<string, string | number>;

/** Browser spacing that `View.preflight` resets to zero. */
const PREFLIGHT_RESET = /^(margin|padding)(-|$)/;

/** The border, padding, background and font a browser draws form controls with. */
export function controlStyle(block: number, inline: number, border: string, radius: number, background: string, align?: string): Declarations {
  const style: Declarations = {
    'padding-top': block,
    'padding-right': inline,
    'padding-bottom': block,
    'padding-left': inline,
    border,
    'border-top-left-radius': radius,
    'border-top-right-radius': radius,
    'border-bottom-right-radius': radius,
    'border-bottom-left-radius': radius,
    'background-color': background,
    'font-size': '16px',
    'font-weight': 'normal',
    'font-style': 'normal',
  };
  if (align) style['text-align'] = align;
  return style;
}

export const CONTROL_BORDER = '1 solid #767676';
export const BUTTON_STYLE = controlStyle(1, 6, CONTROL_BORDER, 4, '#efefef', 'center');

export function isPreflightReset(property: string): boolean {
  return View.preflight && PREFLIGHT_RESET.test(property);
}

/**
 * Writes user-agent defaults to the `css:` tier: as local values they would outrank every
 * stylesheet rule, and `ul { margin: 0 }` would silently lose.
 */
export function applyUaCss(view: { style: unknown }, declarations: Declarations): void {
  const style = view.style as Record<string, unknown>;
  for (const property in declarations) {
    if (!isPreflightReset(property)) style[`css:${property}`] = declarations[property];
  }
}
