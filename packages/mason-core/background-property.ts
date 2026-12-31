// Generated from tools/scripts/style-keys/background-buffer.schema by tools/scripts/style-keys/generate.mjs. Do not edit.

/** Background property codes for the native setters. */
export const BackgroundProperty = {
  Shorthand: 0,
  Image: 1,
  Position: 2,
  PositionX: 3,
  PositionY: 4,
  Size: 5,
  Repeat: 6,
  Attachment: 7,
  Origin: 8,
  Clip: 9,
  BlendMode: 10,
} as const;
export type BackgroundProperty = (typeof BackgroundProperty)[keyof typeof BackgroundProperty];
