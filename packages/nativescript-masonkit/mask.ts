// Windows and Linux (mask-spec.ts); iOS and Android set masks natively.

export const WINDOWS_MASK_PROPERTIES: ReadonlySet<string> = new Set();

export function encodeWindowsMask(_css: ReadonlyMap<string, string>): string {
  return '';
}
