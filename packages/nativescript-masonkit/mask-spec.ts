// The JSON Css.SetMask takes on Windows and Linux: the mask-* layer longhands, clip-path and the
// mask-border longhands as written, for mason-core to parse.

const MASK_LONGHANDS = ['mask-image', 'mask-size', 'mask-position', 'mask-repeat', 'mask-origin', 'mask-clip', 'mask-mode', 'mask-composite'];
const MASK_BORDER_LONGHANDS = ['mask-border-source', 'mask-border-slice', 'mask-border-width', 'mask-border-outset', 'mask-border-repeat', 'mask-border-mode'];

const isSet = (value: string | undefined) => !!value && value.toLowerCase() !== 'none';

/** mask-*, clip-path and mask-border longhands as `{ m?, cp?, mb? }`, or '' for none. */
export function encodeWindowsMask(css: ReadonlyMap<string, string>): string {
  const spec: Record<string, unknown> = {};
  const get = (name: string) => (css.get(name) ?? '').trim();
  if (isSet(get('mask-image'))) spec.m = MASK_LONGHANDS.map(get);
  const clip = get('clip-path');
  if (isSet(clip)) spec.cp = clip;
  if (isSet(get('mask-border-source'))) spec.mb = MASK_BORDER_LONGHANDS.map(get);
  return Object.keys(spec).length ? JSON.stringify(spec) : '';
}

/** Longhands that feed Css.SetMask. */
export const WINDOWS_MASK_PROPERTIES = new Set([...MASK_LONGHANDS, 'clip-path', ...MASK_BORDER_LONGHANDS]);
