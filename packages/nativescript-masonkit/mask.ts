// Windows and Linux (mask-spec.ts); iOS and Android parse masks natively.

/** What the encoder needs from the element's style. */
export interface WindowsMaskContext {
  /** A CSS length (not a percentage) in DIPs, or undefined. */
  length(token: string): number | undefined;
  /** A CSS colour as 0xAARRGGBB, or null. */
  color(value: string): number | null;
  linear(value: string): { angle: number; corner?: [number, number]; offsets: number[]; colors: number[]; positions?: Array<number | null>; lengths?: Array<number | null> } | null;
  radial(value: string): { cx: number; cy: number; rx: number; ry: number; offsets: number[]; colors: number[]; positions?: Array<number | null>; lengths?: Array<number | null>; circle?: number; circleRadius?: number } | null;
  /** A url() target as a path or data URI the native side can load. */
  source(url: string): string;
}

export const WINDOWS_MASK_PROPERTIES: ReadonlySet<string> = new Set();

export function encodeWindowsMask(_css: ReadonlyMap<string, string>, _ctx: WindowsMaskContext): string {
  return '';
}

export function encodeWindowsBorderImage(_value: string, _ctx: WindowsMaskContext): string {
  return '';
}
