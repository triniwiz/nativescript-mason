import * as nsCore from '@nativescript/core';
import { layout as coreLayout } from '@nativescript/core/utils';
import { configureMasonHost, makeMasonColor, pureArgbToHex, pureJoinPath, pureParseColor } from '@triniwiz/mason-core/host';
import { arrayBufferOf, masonEngine } from './panel-helpers';
import { encodeWindowsMask, WINDOWS_MASK_PROPERTIES } from './mask';

let configured = false;

/** Wires `@triniwiz/mason-core`'s host hooks to `@nativescript/core` and MasonKit platform helpers. */
export function ensureMasonCoreHost(): void {
  if (configured) return;
  configured = true;

  // Test stubs alias `@nativescript/core` to a subset barrel where `knownFolders` / `path` may be omitted.
  const core: Partial<typeof nsCore> = nsCore;
  const CoreColor = core.Color;
  const hasCoreColor = Boolean(CoreColor && typeof CoreColor.isValid === 'function');

  configureMasonHost({
    getDisplayDensity: () => coreLayout.getDisplayDensity(),
    getScreenScale: () => {
      const scale = core.Screen?.mainScreen?.scale;
      return typeof scale === 'number' && scale > 0 ? scale : coreLayout.getDisplayDensity();
    },
    getAppFolder: () => core.knownFolders?.currentApp?.()?.path ?? '',
    joinPath: (...parts: string[]) => (typeof core.path?.join === 'function' ? core.path.join(...parts) : pureJoinPath(...parts)),
    unsetValue: 'unsetValue' in nsCore ? nsCore.unsetValue : Symbol.for('mason.unsetValue'),
    parseColor: (value: string) => {
      if (hasCoreColor && CoreColor) {
        try {
          if (!CoreColor.isValid(value)) return null;
          const c = new CoreColor(value);
          return { r: c.r, g: c.g, b: c.b, a: c.a, argb: c.argb, hex: c.hex };
        } catch {
          return null;
        }
      }
      return pureParseColor(value);
    },
    createColor: (a: number, r: number, g: number, b: number) => (hasCoreColor && CoreColor ? new CoreColor(a, r, g, b) : makeMasonColor(a, r, g, b)),
    argbToHex: (argb: number) => (hasCoreColor && CoreColor ? new CoreColor(argb).hex : pureArgbToHex(argb)),
    colorToRgba: (color: string) => {
      if (hasCoreColor && CoreColor) {
        try {
          const c = new CoreColor(/^color-mix\(/i.test(color) ? color : `color-mix(in srgb, ${color} 100%, transparent)`);
          if (c.argb === -1) return null;
          return `rgba(${c.r}, ${c.g}, ${c.b}, ${+(c.a / 255).toFixed(4)})`;
        } catch {
          return null;
        }
      }
      const parsed = pureParseColor(color);
      return parsed ? `rgba(${parsed.r}, ${parsed.g}, ${parsed.b}, ${+(parsed.a / 255).toFixed(4)})` : null;
    },
    getMasonEngine: masonEngine,
    arrayBufferOf,
    encodeWindowsMask,
    windowsMaskProperties: WINDOWS_MASK_PROPERTIES,
  });
}

ensureMasonCoreHost();
