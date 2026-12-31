import { encodeWindowsMask as encodeMaskSpec, WINDOWS_MASK_PROPERTIES as MASK_SPEC_PROPERTIES } from './mask-spec';
import { IS_DESKTOP } from './platform';

export interface MasonColor {
  readonly r: number;
  readonly g: number;
  readonly b: number;
  readonly a: number;
  readonly argb: number;
  readonly hex: string;
}

export interface MasonHost {
  /** Current display density (device pixels per DIP). */
  getDisplayDensity(): number;
  /** Screen scale factor for Apple / generic platforms. */
  getScreenScale(): number;
  /** Default application root folder used to resolve `~/` URLs. */
  getAppFolder(): string;
  /** Joins filesystem path segments. */
  joinPath(...parts: string[]): string;
  /** Sentinel value representing an unset CSS property. */
  unsetValue: unknown;
  /** Parses a CSS color string into RGBA / ARGB / hex components, or null if invalid. */
  parseColor(value: string): MasonColor | null;
  /** Creates a host-appropriate color representation from a, r, g, b (0-255). */
  createColor(a: number, r: number, g: number, b: number): unknown;
  /** Formats a 32-bit ARGB integer as a CSS hex string (#RRGGBB or #RRGGBBAA). */
  argbToHex(argb: number): string;
  /** Converts modern CSS color syntax (e.g. oklch, color-mix) to rgba(...) or null. */
  colorToRgba(color: string): string | null;
  /** Optional style property sourceKey symbol used for computed color inheritance checks. */
  colorSourceKey?: symbol;
  /** Finds a descendant element by id within a tree root. */
  getViewById(root: any, id: string): any;
  /** Returns the platform Mason engine instance (Windows / Linux / HarmonyOS). */
  getMasonEngine(): any;
  /** Converts a platform buffer handle into an ArrayBuffer. */
  arrayBufferOf(buffer: any): ArrayBuffer;
  /** Encodes mask longhands for Windows/Linux native SetMask. */
  encodeWindowsMask(css: ReadonlyMap<string, string>): string;
  /** Set of CSS mask property names routed through SetMask. */
  windowsMaskProperties: ReadonlySet<string>;
  /** Resolves the JS owner element for a native view reference (used by DOM events). */
  resolveNativeOwner?(nativeTarget: any): any;
  /** Extracts the native view reference from a JS owner element. */
  nativeViewFor?(owner: any): any;
  /** Searches an element subtree for the owner of a native view reference. */
  findOwnerForNativeView?(owner: any, nativeTarget: any): any;
}

const NAMED_COLORS: Record<string, number> = {
  aliceblue: 0xfff0f8ff,
  antiquewhite: 0xfffaebd7,
  aqua: 0xff00ffff,
  aquamarine: 0xff7fffd4,
  azure: 0xfff0ffff,
  beige: 0xfff5f5dc,
  bisque: 0xffffe4c4,
  black: 0xff000000,
  blanchedalmond: 0xffffebcd,
  blue: 0xff0000ff,
  blueviolet: 0xff8a2be2,
  brown: 0xffa52a2a,
  burlywood: 0xffdeb887,
  cadetblue: 0xff5f9ea0,
  chartreuse: 0xff7fff00,
  chocolate: 0xffd2691e,
  coral: 0xffff7f50,
  cornflowerblue: 0xff6495ed,
  cornsilk: 0xfffff8dc,
  crimson: 0xffdc143c,
  cyan: 0xff00ffff,
  darkblue: 0xff00008b,
  darkcyan: 0xff008b8b,
  darkgoldenrod: 0xffb8860b,
  darkgray: 0xffa9a9a9,
  darkgreen: 0xff006400,
  darkgrey: 0xffa9a9a9,
  darkkhaki: 0xffbdb76b,
  darkmagenta: 0xff8b008b,
  darkolivegreen: 0xff556b2f,
  darkorange: 0xffff8c00,
  darkorchid: 0xff9932cc,
  darkred: 0xff8b0000,
  darksalmon: 0xffe9967a,
  darkseagreen: 0xff8fbc8f,
  darkslateblue: 0xff483d8b,
  darkslategray: 0xff2f4f4f,
  darkslategrey: 0xff2f4f4f,
  darkturquoise: 0xff00ced1,
  darkviolet: 0xff9400d3,
  deeppink: 0xffff1493,
  deepskyblue: 0xff00bfff,
  dimgray: 0xff696969,
  dimgrey: 0xff696969,
  dodgerblue: 0xff1e90ff,
  firebrick: 0xffb22222,
  floralwhite: 0xfffffaf0,
  forestgreen: 0xff228b22,
  fuchsia: 0xffff00ff,
  gainsboro: 0xffdcdcdc,
  ghostwhite: 0xfff8f8ff,
  gold: 0xffffd700,
  goldenrod: 0xffdaa520,
  gray: 0xff808080,
  green: 0xff008000,
  greenyellow: 0xffadff2f,
  grey: 0xff808080,
  honeydew: 0xfff0fff0,
  hotpink: 0xffff69b4,
  indianred: 0xffcd5c5c,
  indigo: 0xff4b0082,
  ivory: 0xfffffff0,
  khaki: 0xfff0e68c,
  lavender: 0xffe6e6fa,
  lavenderblush: 0xfffff0f5,
  lawngreen: 0xff7cfc00,
  lemonchiffon: 0xfffffacd,
  lightblue: 0xffadd8e6,
  lightcoral: 0xfff08080,
  lightcyan: 0xffe0ffff,
  lightgoldenrodyellow: 0xfffafad2,
  lightgray: 0xffd3d3d3,
  lightgreen: 0xff90ee90,
  lightgrey: 0xffd3d3d3,
  lightpink: 0xffffb6c1,
  lightsalmon: 0xffffa07a,
  lightseagreen: 0xff20b2aa,
  lightskyblue: 0xff87cefa,
  lightslategray: 0xff778899,
  lightslategrey: 0xff778899,
  lightsteelblue: 0xffb0c4de,
  lightyellow: 0xffffffe0,
  lime: 0xff00ff00,
  limegreen: 0xff32cd32,
  linen: 0xfffaf0e6,
  magenta: 0xffff00ff,
  maroon: 0xff800000,
  mediumaquamarine: 0xff66cdaa,
  mediumblue: 0xff0000cd,
  mediumorchid: 0xffba55d3,
  mediumpurple: 0xff9370db,
  mediumseagreen: 0xff3cb371,
  mediumslateblue: 0xff7b68ee,
  mediumspringgreen: 0xff00fa9a,
  mediumturquoise: 0xff48d1cc,
  mediumvioletred: 0xffc71585,
  midnightblue: 0xff191970,
  mintcream: 0xfff5fffa,
  mistyrose: 0xffffe4e1,
  moccasin: 0xffffe4b5,
  navajowhite: 0xffffdead,
  navy: 0xff000080,
  oldlace: 0xfffdf5e6,
  olive: 0xff808000,
  olivedrab: 0xff6b8e23,
  orange: 0xffffa500,
  orangered: 0xffff4500,
  orchid: 0xffda70d6,
  palegoldenrod: 0xffeee8aa,
  palegreen: 0xff98fb98,
  paleturquoise: 0xffafeeee,
  palevioletred: 0xffdb7093,
  papayawhip: 0xffffefd5,
  peachpuff: 0xffffdab9,
  peru: 0xffcd853f,
  pink: 0xffffc0cb,
  plum: 0xffdda0dd,
  powderblue: 0xffb0e0e6,
  purple: 0xff800080,
  rebeccapurple: 0xff663399,
  red: 0xffff0000,
  rosybrown: 0xffbc8f8f,
  royalblue: 0xff4169e1,
  saddlebrown: 0xff8b4513,
  salmon: 0xfffa8072,
  sandybrown: 0xfff4a460,
  seagreen: 0xff2e8b57,
  seashell: 0xfffff5ee,
  sienna: 0xffa0522d,
  silver: 0xffc0c0c0,
  skyblue: 0xff87ceeb,
  slateblue: 0xff6a5acd,
  slategray: 0xff708090,
  slategrey: 0xff708090,
  snow: 0xfffffafa,
  springgreen: 0xff00ff7f,
  steelblue: 0xff4682b4,
  tan: 0xffd2b48c,
  teal: 0xff008080,
  thistle: 0xffd8bfd8,
  tomato: 0xffff6347,
  transparent: 0x00000000,
  turquoise: 0xff40e0d0,
  violet: 0xffee82ee,
  wheat: 0xfff5deb3,
  white: 0xffffffff,
  whitesmoke: 0xfff5f5f5,
  yellow: 0xffffff00,
  yellowgreen: 0xff9acd32,
};

function clampByte(n: number): number {
  return Math.max(0, Math.min(255, Math.round(n)));
}

function hex2(n: number): string {
  return (n & 0xff).toString(16).padStart(2, '0').toUpperCase();
}

export function pureArgbToHex(argb: number): string {
  const u = argb >>> 0;
  const a = (u >>> 24) & 0xff;
  const r = (u >>> 16) & 0xff;
  const g = (u >>> 8) & 0xff;
  const b = u & 0xff;
  return a === 0xff ? `#${hex2(r)}${hex2(g)}${hex2(b)}` : `#${hex2(r)}${hex2(g)}${hex2(b)}${hex2(a)}`;
}

export function makeMasonColor(a: number, r: number, g: number, b: number): MasonColor {
  const ca = clampByte(a);
  const cr = clampByte(r);
  const cg = clampByte(g);
  const cb = clampByte(b);
  const argb = (((ca << 24) | (cr << 16) | (cg << 8) | cb) >>> 0);
  const hex = pureArgbToHex(argb);
  return {
    r: cr,
    g: cg,
    b: cb,
    a: ca,
    argb,
    hex,
    toString() {
      return hex;
    },
  } as MasonColor;
}

const CSS_NUMBER_RE = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i;

function parseStrictNumber(token: string): number {
  if (!CSS_NUMBER_RE.test(token)) return NaN;
  const n = Number(token);
  return Number.isFinite(n) ? n : NaN;
}

function parseRgbChannel(token: string): number {
  if (token.endsWith('%')) {
    const pct = parseStrictNumber(token.slice(0, -1));
    return Number.isFinite(pct) ? clampByte((pct / 100) * 255) : NaN;
  }
  const n = parseStrictNumber(token);
  return Number.isFinite(n) ? clampByte(n) : NaN;
}

function parseAlphaChannel(token: string): number {
  if (token.endsWith('%')) {
    const pct = parseStrictNumber(token.slice(0, -1));
    return Number.isFinite(pct) ? clampByte((pct / 100) * 255) : NaN;
  }
  const n = parseStrictNumber(token);
  return Number.isFinite(n) ? clampByte(n * 255) : NaN;
}

function splitColorArgs(body: string): { channels: [string, string, string]; alpha?: string } | null {
  const trimmed = body.trim();
  if (!trimmed) return null;
  const hasComma = trimmed.includes(',');
  const hasSlash = trimmed.includes('/');
  if (hasComma && hasSlash) return null;
  if (hasComma) {
    const parts = trimmed.split(',').map((p) => p.trim());
    if (parts.length !== 3 && parts.length !== 4) return null;
    if (parts.some((p) => !p || /\s/.test(p))) return null;
    return {
      channels: [parts[0], parts[1], parts[2]],
      alpha: parts.length === 4 ? parts[3] : undefined,
    };
  }
  if (hasSlash) {
    const slashParts = trimmed.split('/');
    if (slashParts.length !== 2) return null;
    const left = slashParts[0].trim();
    const right = slashParts[1].trim();
    if (!left || !right || /\s/.test(right)) return null;
    const channels = left.split(/\s+/);
    if (channels.length !== 3) return null;
    return { channels: [channels[0], channels[1], channels[2]], alpha: right };
  }
  const channels = trimmed.split(/\s+/);
  if (channels.length !== 3) return null;
  return { channels: [channels[0], channels[1], channels[2]] };
}

function hslToRgb(h: number, s: number, l: number): [number, number, number] {
  const hue = ((h % 360) + 360) % 360;
  const sat = Math.max(0, Math.min(1, s));
  const lig = Math.max(0, Math.min(1, l));
  const c = (1 - Math.abs(2 * lig - 1)) * sat;
  const x = c * (1 - Math.abs(((hue / 60) % 2) - 1));
  const m = lig - c / 2;
  let r1 = 0;
  let g1 = 0;
  let b1 = 0;
  if (hue < 60) [r1, g1, b1] = [c, x, 0];
  else if (hue < 120) [r1, g1, b1] = [x, c, 0];
  else if (hue < 180) [r1, g1, b1] = [0, c, x];
  else if (hue < 240) [r1, g1, b1] = [0, x, c];
  else if (hue < 300) [r1, g1, b1] = [x, 0, c];
  else [r1, g1, b1] = [c, 0, x];
  return [clampByte((r1 + m) * 255), clampByte((g1 + m) * 255), clampByte((b1 + m) * 255)];
}

function parseHue(token: string): number {
  const lower = token.toLowerCase();
  if (lower.endsWith('deg')) return parseStrictNumber(lower.slice(0, -3));
  if (lower.endsWith('grad')) return parseStrictNumber(lower.slice(0, -4)) * 0.9;
  if (lower.endsWith('rad')) return (parseStrictNumber(lower.slice(0, -3)) * 180) / Math.PI;
  if (lower.endsWith('turn')) return parseStrictNumber(lower.slice(0, -4)) * 360;
  return parseStrictNumber(lower);
}

/** Pure CSS color parser supporting hex (#RGB/#RGBA/#RRGGBB/#RRGGBBAA), rgb/rgba, hsl/hsla, and named colors. */
export function pureParseColor(raw: string): MasonColor | null {
  if (typeof raw !== 'string') return null;
  const text = raw.trim().toLowerCase();
  if (!text) return null;

  const named = NAMED_COLORS[text];
  if (named !== undefined) {
    return makeMasonColor((named >>> 24) & 0xff, (named >>> 16) & 0xff, (named >>> 8) & 0xff, named & 0xff);
  }

  if (text.startsWith('#')) {
    const hex = text.slice(1);
    if (!/^[0-9a-f]+$/i.test(hex)) return null;
    if (hex.length === 3) {
      const r = parseInt(hex[0] + hex[0], 16);
      const g = parseInt(hex[1] + hex[1], 16);
      const b = parseInt(hex[2] + hex[2], 16);
      return makeMasonColor(255, r, g, b);
    }
    if (hex.length === 4) {
      const r = parseInt(hex[0] + hex[0], 16);
      const g = parseInt(hex[1] + hex[1], 16);
      const b = parseInt(hex[2] + hex[2], 16);
      const a = parseInt(hex[3] + hex[3], 16);
      return makeMasonColor(a, r, g, b);
    }
    if (hex.length === 6) {
      const n = parseInt(hex, 16);
      return makeMasonColor(255, (n >> 16) & 0xff, (n >> 8) & 0xff, n & 0xff);
    }
    if (hex.length === 8) {
      // Standard CSS #RRGGBBAA
      const n = parseInt(hex, 16);
      return makeMasonColor(n & 0xff, (n >>> 24) & 0xff, (n >>> 16) & 0xff, (n >>> 8) & 0xff);
    }
    return null;
  }

  const rgbMatch = /^rgba?\((.+)\)$/.exec(text);
  if (rgbMatch) {
    const args = splitColorArgs(rgbMatch[1]);
    if (!args) return null;
    const r = parseRgbChannel(args.channels[0]);
    const g = parseRgbChannel(args.channels[1]);
    const b = parseRgbChannel(args.channels[2]);
    const a = args.alpha !== undefined ? parseAlphaChannel(args.alpha) : 255;
    if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b) || Number.isNaN(a)) return null;
    return makeMasonColor(a, r, g, b);
  }

  const hslMatch = /^hsla?\((.+)\)$/.exec(text);
  if (hslMatch) {
    const args = splitColorArgs(hslMatch[1]);
    if (!args) return null;
    const h = parseHue(args.channels[0]);
    const s = args.channels[1].endsWith('%') ? parseStrictNumber(args.channels[1].slice(0, -1)) / 100 : NaN;
    const l = args.channels[2].endsWith('%') ? parseStrictNumber(args.channels[2].slice(0, -1)) / 100 : NaN;
    const a = args.alpha !== undefined ? parseAlphaChannel(args.alpha) : 255;
    if (Number.isNaN(h) || Number.isNaN(s) || Number.isNaN(l) || Number.isNaN(a)) return null;
    const [r, g, b] = hslToRgb(h, s, l);
    return makeMasonColor(a, r, g, b);
  }

  return null;
}

export function pureJoinPath(...parts: string[]): string {
  const cleaned = parts.filter((p) => p !== '');
  if (cleaned.length === 0) return '';
  const sep = cleaned[0].includes('\\') ? '\\' : '/';
  return cleaned
    .map((part, i) => (i === 0 ? part.replace(/[\\/]+$/, '') : part.replace(/^[\\/]+|[\\/]+$/g, '')))
    .filter(Boolean)
    .join(sep);
}

function pureGetViewById(root: any, id: string): any {
  if (!root || !id) return undefined;
  if (root.id === id) return root;
  let found: any;
  root.eachChild?.((child: any) => {
    found = pureGetViewById(child, id);
    return !found;
  });
  return found;
}

function defaultHost(): MasonHost {
  const isDesktop = IS_DESKTOP;
  return {
    getDisplayDensity: () => 1,
    getScreenScale: () => currentHost.getDisplayDensity(),
    getAppFolder: () => '',
    joinPath: pureJoinPath,
    unsetValue: Symbol.for('mason.unsetValue'),
    parseColor: pureParseColor,
    createColor: (a, r, g, b) => makeMasonColor(a, r, g, b),
    argbToHex: pureArgbToHex,
    colorToRgba: (color: string) => {
      const parsed = currentHost.parseColor(color);
      if (!parsed) return null;
      return `rgba(${parsed.r}, ${parsed.g}, ${parsed.b}, ${+(parsed.a / 255).toFixed(4)})`;
    },
    colorSourceKey: undefined,
    getViewById: pureGetViewById,
    getMasonEngine: () => {
      const engine = (globalThis as any).NativeScript?.Mason?.Mason?.Instance?.();
      if (engine) return engine;
      throw new Error('masonEngine is only available on Windows, Linux, or HarmonyOS');
    },
    arrayBufferOf: (buffer: any) => buffer as ArrayBuffer,
    encodeWindowsMask: (css) => (isDesktop ? encodeMaskSpec(css) : ''),
    windowsMaskProperties: isDesktop ? MASK_SPEC_PROPERTIES : new Set<string>(),
  };
}

let currentHost: MasonHost = defaultHost();

/** Merges host platform callbacks into the active MasonHost. */
export function configureMasonHost(overrides: Partial<MasonHost>): void {
  currentHost = { ...currentHost, ...overrides };
}

/** Returns the active MasonHost (safe standalone defaults when unconfigured). */
export function getMasonHost(): MasonHost {
  return currentHost;
}

/** Restores the default standalone MasonHost (primarily for tests). */
export function resetMasonHost(): void {
  currentHost = defaultHost();
}
