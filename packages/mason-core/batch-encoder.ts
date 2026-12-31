/**
 * MASON_BATCH_PROTOCOL v1 — little-endian, 4-byte aligned binary command encoder + verifier decoder.
 *
 * Wire layout:
 * - Header (8B): `[u32 magic = 0x4D424154 ("MBAT")][u16 version = 1][u16 reserved = 0]`
 * - Record header (8B): `[u8 opcode][u8 flags][u16 extra][u32 node_id]`
 * - Followed by opcode-specific payload padded to a 4-byte boundary.
 * - UTF-8 strings are stored deduplicated in a separate string blob referenced by `(str_offset, str_len)`.
 */

export const MASON_BATCH_MAGIC = 0x4d424154; // "MBAT"
export const MASON_BATCH_VERSION = 1;
export const MASON_BATCH_HEADER_SIZE = 8;

const MASON_STYLE_BUFFER_SIZE = 920;
const MASON_STYLE_REF_COUNT_START = 320;
const MASON_STYLE_REF_COUNT_END = 324;

export const MasonBatchOpcode = {
  OP_CREATE_NODE: 0x01,
  OP_DESTROY_NODE: 0x02,
  OP_INSERT_CHILD: 0x03,
  OP_REMOVE_CHILD: 0x04,
  OP_WRITE_STYLE_BYTES: 0x05,
  OP_COMMIT_STYLE: 0x06,
  OP_APPLY_CSS_DECLS: 0x07,
  OP_SET_TEXT: 0x08,
  OP_SET_IMAGE_SRC: 0x09,
  OP_SET_SCROLL_OPTIONS: 0x0a,
  OP_SET_INPUT_PROP: 0x0b,
  OP_SET_EVENT_MASK: 0x0c,
  OP_LAYOUT_ROOT: 0x0d,
  OP_SET_PSEUDO_STATE: 0x0e,
  OP_SET_ARIA: 0x0f,
} as const;
export type MasonBatchOpcode = (typeof MasonBatchOpcode)[keyof typeof MasonBatchOpcode];

export const MasonBatchNodeKind = {
  View: 0,
  Text: 1,
  TextNode: 2,
  Image: 3,
  Scroll: 4,
  Button: 5,
  Input: 6,
  TextArea: 7,
  List: 8,
  Li: 9,
  Br: 10,
  Foreign: 11,
} as const;
export type MasonBatchNodeKind = (typeof MasonBatchNodeKind)[keyof typeof MasonBatchNodeKind];

export const MasonBatchNodeFlag = {
  None: 0,
  IsAnonymous: 1 << 0,
} as const;
export type MasonBatchNodeFlag = (typeof MasonBatchNodeFlag)[keyof typeof MasonBatchNodeFlag];

export const MasonBatchScrollFlag = {
  None: 0,
  ScrollX: 1 << 0,
  ScrollY: 1 << 1,
  ShowIndicator: 1 << 2,
} as const;
export type MasonBatchScrollFlag = (typeof MasonBatchScrollFlag)[keyof typeof MasonBatchScrollFlag];

export const MasonBatchScrollExtra = {
  None: 0,
  ApplyScrollTo: 1 << 0,
} as const;
export type MasonBatchScrollExtra = (typeof MasonBatchScrollExtra)[keyof typeof MasonBatchScrollExtra];

export const MasonBatchInputProp = {
  Value: 1,
  Placeholder: 2,
  Disabled: 3,
  Readonly: 4,
  Secure: 5,
  Multiline: 6,
  MaxLength: 7,
  Checked: 8,
  Focus: 9,
} as const;
export type MasonBatchInputProp = (typeof MasonBatchInputProp)[keyof typeof MasonBatchInputProp];

export const MasonBatchEventMask = {
  None: 0,
  TapClick: 1 << 0,
  Pointer: 1 << 1,
  Hover: 1 << 2,
  InputChange: 1 << 3,
  FocusBlur: 1 << 4,
  Scroll: 1 << 5,
  Layout: 1 << 6,
  Key: 1 << 7,
} as const;
export type MasonBatchEventMask = (typeof MasonBatchEventMask)[keyof typeof MasonBatchEventMask];

export const MasonBatchAriaProp = {
  Label: 1,
  Role: 2,
  Checked: 3,
  Disabled: 4,
  Expanded: 5,
  Hidden: 6,
  Selected: 7,
  Live: 8,
  ValueMin: 9,
  ValueMax: 10,
  ValueNow: 11,
  ValueText: 12,
} as const;
export type MasonBatchAriaProp = (typeof MasonBatchAriaProp)[keyof typeof MasonBatchAriaProp];

export interface MasonBatchResult {
  commands: Uint8Array;
  strings: Uint8Array;
  commandCount: number;
}

const textEncoder = typeof TextEncoder !== 'undefined' ? new TextEncoder() : null;
const textDecoder = typeof TextDecoder !== 'undefined' ? new TextDecoder('utf-8', { fatal: true }) : null;

function encodeUtf8(value: string): Uint8Array {
  if (textEncoder) return textEncoder.encode(value);
  const bytes: number[] = [];
  for (let i = 0; i < value.length; i++) {
    let code = value.charCodeAt(i);
    if (code >= 0xd800 && code <= 0xdbff && i + 1 < value.length) {
      const next = value.charCodeAt(i + 1);
      if (next >= 0xdc00 && next <= 0xdfff) {
        code = ((code - 0xd800) << 10) + (next - 0xdc00) + 0x10000;
        i++;
      }
    }
    if (code < 0x80) {
      bytes.push(code);
    } else if (code < 0x800) {
      bytes.push(0xc0 | (code >> 6), 0x80 | (code & 0x3f));
    } else if (code < 0x10000) {
      bytes.push(0xe0 | (code >> 12), 0x80 | ((code >> 6) & 0x3f), 0x80 | (code & 0x3f));
    } else {
      bytes.push(0xf0 | (code >> 18), 0x80 | ((code >> 12) & 0x3f), 0x80 | ((code >> 6) & 0x3f), 0x80 | (code & 0x3f));
    }
  }
  return new Uint8Array(bytes);
}

export function decodeUtf8Fallback(bytes: Uint8Array): string {
  let out = '';
  let i = 0;
  const len = bytes.length;
  while (i < len) {
    const b0 = bytes[i++];
    if (b0 < 0x80) {
      out += String.fromCharCode(b0);
    } else if (b0 >= 0xc2 && b0 <= 0xdf) {
      if (i >= len) throw new TypeError('Invalid UTF-8: truncated 2-byte sequence');
      const b1 = bytes[i++];
      if ((b1 & 0xc0) !== 0x80) throw new TypeError('Invalid UTF-8: invalid continuation byte');
      out += String.fromCharCode(((b0 & 0x1f) << 6) | (b1 & 0x3f));
    } else if (b0 >= 0xe0 && b0 <= 0xef) {
      if (i + 1 >= len) throw new TypeError('Invalid UTF-8: truncated 3-byte sequence');
      const b1 = bytes[i++];
      const b2 = bytes[i++];
      if ((b1 & 0xc0) !== 0x80 || (b2 & 0xc0) !== 0x80) throw new TypeError('Invalid UTF-8: invalid continuation byte');
      if (b0 === 0xe0 && b1 < 0xa0) throw new TypeError('Invalid UTF-8: overlong 3-byte sequence');
      if (b0 === 0xed && b1 >= 0xa0) throw new TypeError('Invalid UTF-8: UTF-16 surrogate code point');
      out += String.fromCharCode(((b0 & 0x0f) << 12) | ((b1 & 0x3f) << 6) | (b2 & 0x3f));
    } else if (b0 >= 0xf0 && b0 <= 0xf4) {
      if (i + 2 >= len) throw new TypeError('Invalid UTF-8: truncated 4-byte sequence');
      const b1 = bytes[i++];
      const b2 = bytes[i++];
      const b3 = bytes[i++];
      if ((b1 & 0xc0) !== 0x80 || (b2 & 0xc0) !== 0x80 || (b3 & 0xc0) !== 0x80) throw new TypeError('Invalid UTF-8: invalid continuation byte');
      if (b0 === 0xf0 && b1 < 0x90) throw new TypeError('Invalid UTF-8: overlong 4-byte sequence');
      if (b0 === 0xf4 && b1 >= 0x90) throw new TypeError('Invalid UTF-8: code point above U+10FFFF');
      const cp = (((b0 & 0x07) << 18) | ((b1 & 0x3f) << 12) | ((b2 & 0x3f) << 6) | (b3 & 0x3f)) - 0x10000;
      out += String.fromCharCode(0xd800 + (cp >> 10), 0xdc00 + (cp & 0x3ff));
    } else {
      throw new TypeError(`Invalid UTF-8 lead byte: 0x${b0.toString(16)}`);
    }
  }
  return out;
}

function decodeUtf8(bytes: Uint8Array): string {
  if (textDecoder) return textDecoder.decode(bytes);
  return decodeUtf8Fallback(bytes);
}

function validateStyleWriteRange(styleOffset: number, byteLen: number): void {
  if (!Number.isInteger(styleOffset) || !Number.isInteger(byteLen) || styleOffset < 0 || byteLen < 0 || styleOffset + byteLen > MASON_STYLE_BUFFER_SIZE) {
    throw new RangeError(`MasonBatch OP_WRITE_STYLE_BYTES range [${styleOffset}..${styleOffset + byteLen}) exceeds style buffer size ${MASON_STYLE_BUFFER_SIZE}`);
  }
  if (byteLen > 0 && styleOffset < MASON_STYLE_REF_COUNT_END && styleOffset + byteLen > MASON_STYLE_REF_COUNT_START) {
    throw new RangeError(`MasonBatch OP_WRITE_STYLE_BYTES range [${styleOffset}..${styleOffset + byteLen}) overlaps reserved REF_COUNT [${MASON_STYLE_REF_COUNT_START}..${MASON_STYLE_REF_COUNT_END})`);
  }
}

function align4(n: number): number {
  return (n + 3) & ~3;
}

/**
 * Stateful, reusable binary encoder for `MASON_BATCH_PROTOCOL v1`.
 * Allocates growable ArrayBuffers and deduplicates UTF-8 strings per batch.
 */
export class MasonBatchEncoder {
  private cmdBuf: ArrayBuffer;
  private cmdBytes: Uint8Array;
  private cmdView: DataView;
  private cmdPos = 0;

  private strBuf: ArrayBuffer;
  private strBytes: Uint8Array;
  private strPos = 0;
  private strTable = new Map<string, { offset: number; length: number }>();

  private count = 0;

  constructor(initialCommandBytes = 4096, initialStringBytes = 1024) {
    this.cmdBuf = new ArrayBuffer(Math.max(64, align4(initialCommandBytes)));
    this.cmdBytes = new Uint8Array(this.cmdBuf);
    this.cmdView = new DataView(this.cmdBuf);

    this.strBuf = new ArrayBuffer(Math.max(64, initialStringBytes));
    this.strBytes = new Uint8Array(this.strBuf);

    this.writeHeader();
  }

  get commandCount(): number {
    return this.count;
  }

  get byteLength(): number {
    return this.cmdPos;
  }

  get stringByteLength(): number {
    return this.strPos;
  }

  /** Resets cursors and string deduplication table while retaining underlying slabs. */
  reset(): void {
    this.cmdPos = 0;
    this.strPos = 0;
    this.count = 0;
    this.strTable.clear();
    this.writeHeader();
  }

  /** Returns subarray views of the encoded command buffer and UTF-8 string blob. */
  finish(): MasonBatchResult {
    return {
      commands: this.cmdBytes.subarray(0, this.cmdPos),
      strings: this.strBytes.subarray(0, this.strPos),
      commandCount: this.count,
    };
  }

  private writeHeader(): void {
    this.ensureCmd(MASON_BATCH_HEADER_SIZE);
    this.cmdView.setUint32(0, MASON_BATCH_MAGIC, true);
    this.cmdView.setUint16(4, MASON_BATCH_VERSION, true);
    this.cmdView.setUint16(6, 0, true);
    this.cmdPos = MASON_BATCH_HEADER_SIZE;
  }

  private ensureCmd(extraBytes: number): void {
    const needed = this.cmdPos + extraBytes;
    if (needed <= this.cmdBuf.byteLength) return;
    let next = this.cmdBuf.byteLength * 2;
    while (next < needed) next *= 2;
    const buf = new ArrayBuffer(next);
    const bytes = new Uint8Array(buf);
    bytes.set(this.cmdBytes.subarray(0, this.cmdPos));
    this.cmdBuf = buf;
    this.cmdBytes = bytes;
    this.cmdView = new DataView(buf);
  }

  private ensureStr(extraBytes: number): void {
    const needed = this.strPos + extraBytes;
    if (needed <= this.strBuf.byteLength) return;
    let next = this.strBuf.byteLength * 2;
    while (next < needed) next *= 2;
    const buf = new ArrayBuffer(next);
    const bytes = new Uint8Array(buf);
    bytes.set(this.strBytes.subarray(0, this.strPos));
    this.strBuf = buf;
    this.strBytes = bytes;
  }

  /** Interns a UTF-8 string into the string slab, deduplicating identical entries. */
  internString(value: string): { offset: number; length: number } {
    const existing = this.strTable.get(value);
    if (existing) return existing;
    const encoded = encodeUtf8(value);
    this.ensureStr(encoded.byteLength);
    const offset = this.strPos;
    this.strBytes.set(encoded, offset);
    this.strPos += encoded.byteLength;
    const entry = { offset, length: encoded.byteLength };
    this.strTable.set(value, entry);
    return entry;
  }

  private writeRecordHeader(opcode: MasonBatchOpcode, nodeId: number, flags = 0, extra = 0): void {
    this.cmdView.setUint8(this.cmdPos, opcode & 0xff);
    this.cmdView.setUint8(this.cmdPos + 1, flags & 0xff);
    this.cmdView.setUint16(this.cmdPos + 2, extra & 0xffff, true);
    this.cmdView.setUint32(this.cmdPos + 4, nodeId >>> 0, true);
    this.cmdPos += 8;
    this.count++;
  }

  /** 0x01 OP_CREATE_NODE (12B) */
  createNode(nodeId: number, kind: MasonBatchNodeKind, subkind = 0, nodeFlags = 0, flags = 0, extra = 0): this {
    this.ensureCmd(12);
    this.writeRecordHeader(MasonBatchOpcode.OP_CREATE_NODE, nodeId, flags, extra);
    this.cmdView.setUint8(this.cmdPos, kind & 0xff);
    this.cmdView.setUint8(this.cmdPos + 1, subkind & 0xff);
    this.cmdView.setUint16(this.cmdPos + 2, nodeFlags & 0xffff, true);
    this.cmdPos += 4;
    return this;
  }

  /** 0x02 OP_DESTROY_NODE (8B) */
  destroyNode(nodeId: number, flags = 0, extra = 0): this {
    this.ensureCmd(8);
    this.writeRecordHeader(MasonBatchOpcode.OP_DESTROY_NODE, nodeId, flags, extra);
    return this;
  }

  /** 0x03 OP_INSERT_CHILD (16B): index = -1 appends */
  insertChild(nodeId: number, childId: number, index = -1, flags = 0, extra = 0): this {
    this.ensureCmd(16);
    this.writeRecordHeader(MasonBatchOpcode.OP_INSERT_CHILD, nodeId, flags, extra);
    this.cmdView.setUint32(this.cmdPos, childId >>> 0, true);
    this.cmdView.setInt32(this.cmdPos + 4, index | 0, true);
    this.cmdPos += 8;
    return this;
  }

  /** 0x04 OP_REMOVE_CHILD (12B) */
  removeChild(nodeId: number, childId: number, flags = 0, extra = 0): this {
    this.ensureCmd(12);
    this.writeRecordHeader(MasonBatchOpcode.OP_REMOVE_CHILD, nodeId, flags, extra);
    this.cmdView.setUint32(this.cmdPos, childId >>> 0, true);
    this.cmdPos += 4;
    return this;
  }

  /** 0x05 OP_WRITE_STYLE_BYTES (12B + align4(byte_len)) */
  writeStyleBytes(nodeId: number, styleOffset: number, data: Uint8Array, flags = 0, extra = 0): this {
    const byteLen = data.byteLength;
    validateStyleWriteRange(styleOffset, byteLen);
    const padded = align4(byteLen);
    this.ensureCmd(12 + padded);
    this.writeRecordHeader(MasonBatchOpcode.OP_WRITE_STYLE_BYTES, nodeId, flags, extra);
    this.cmdView.setUint16(this.cmdPos, styleOffset & 0xffff, true);
    this.cmdView.setUint16(this.cmdPos + 2, byteLen & 0xffff, true);
    this.cmdPos += 4;
    this.cmdBytes.set(data, this.cmdPos);
    if (padded > byteLen) {
      this.cmdBytes.fill(0, this.cmdPos + byteLen, this.cmdPos + padded);
    }
    this.cmdPos += padded;
    return this;
  }

  /** 0x06 OP_COMMIT_STYLE (24B) */
  commitStyle(nodeId: number, stateLowLo: number, stateLowHi: number, stateHighLo: number, stateHighHi: number, flags = 0, extra = 0): this {
    this.ensureCmd(24);
    this.writeRecordHeader(MasonBatchOpcode.OP_COMMIT_STYLE, nodeId, flags, extra);
    this.cmdView.setUint32(this.cmdPos, stateLowLo >>> 0, true);
    this.cmdView.setUint32(this.cmdPos + 4, stateLowHi >>> 0, true);
    this.cmdView.setUint32(this.cmdPos + 8, stateHighLo >>> 0, true);
    this.cmdView.setUint32(this.cmdPos + 12, stateHighHi >>> 0, true);
    this.cmdPos += 16;
    return this;
  }

  /** 0x07 OP_APPLY_CSS_DECLS (16B) */
  applyCssDecls(nodeId: number, cssDecls: string, flags = 0, extra = 0): this {
    const { offset, length } = this.internString(cssDecls);
    this.ensureCmd(16);
    this.writeRecordHeader(MasonBatchOpcode.OP_APPLY_CSS_DECLS, nodeId, flags, extra);
    this.cmdView.setUint32(this.cmdPos, offset >>> 0, true);
    this.cmdView.setUint32(this.cmdPos + 4, length >>> 0, true);
    this.cmdPos += 8;
    return this;
  }

  /** 0x08 OP_SET_TEXT (16B) */
  setText(nodeId: number, text: string, flags = 0, extra = 0): this {
    const { offset, length } = this.internString(text);
    this.ensureCmd(16);
    this.writeRecordHeader(MasonBatchOpcode.OP_SET_TEXT, nodeId, flags, extra);
    this.cmdView.setUint32(this.cmdPos, offset >>> 0, true);
    this.cmdView.setUint32(this.cmdPos + 4, length >>> 0, true);
    this.cmdPos += 8;
    return this;
  }

  /** 0x09 OP_SET_IMAGE_SRC (16B) */
  setImageSrc(nodeId: number, src: string, flags = 0, extra = 0): this {
    const { offset, length } = this.internString(src);
    this.ensureCmd(16);
    this.writeRecordHeader(MasonBatchOpcode.OP_SET_IMAGE_SRC, nodeId, flags, extra);
    this.cmdView.setUint32(this.cmdPos, offset >>> 0, true);
    this.cmdView.setUint32(this.cmdPos + 4, length >>> 0, true);
    this.cmdPos += 8;
    return this;
  }

  /** 0x0A OP_SET_SCROLL_OPTIONS (20B): extra bit0 = apply scrollTo */
  setScrollOptions(nodeId: number, scrollFlags: number, scrollX = 0, scrollY = 0, applyScrollTo = false, flags = 0): this {
    this.ensureCmd(20);
    const extra = applyScrollTo ? MasonBatchScrollExtra.ApplyScrollTo : 0;
    this.writeRecordHeader(MasonBatchOpcode.OP_SET_SCROLL_OPTIONS, nodeId, flags, extra);
    this.cmdView.setUint32(this.cmdPos, scrollFlags >>> 0, true);
    this.cmdView.setFloat32(this.cmdPos + 4, scrollX, true);
    this.cmdView.setFloat32(this.cmdPos + 8, scrollY, true);
    this.cmdPos += 12;
    return this;
  }

  /** 0x0B OP_SET_INPUT_PROP (20B) */
  setInputProp(nodeId: number, propId: MasonBatchInputProp, intVal = 0, strVal?: string, flags = 0, extra = 0): this {
    if (!Number.isInteger(intVal) || intVal < 0 || intVal > 0xffff) {
      throw new RangeError(`MasonBatch OP_SET_INPUT_PROP intVal ${intVal} out of uint16 range [0..65535]`);
    }
    const str = strVal !== undefined ? this.internString(strVal) : { offset: 0, length: 0 };
    this.ensureCmd(20);
    this.writeRecordHeader(MasonBatchOpcode.OP_SET_INPUT_PROP, nodeId, flags, extra);
    this.cmdView.setUint16(this.cmdPos, propId & 0xffff, true);
    this.cmdView.setUint16(this.cmdPos + 2, intVal & 0xffff, true);
    this.cmdView.setUint32(this.cmdPos + 4, str.offset >>> 0, true);
    this.cmdView.setUint32(this.cmdPos + 8, str.length >>> 0, true);
    this.cmdPos += 12;
    return this;
  }

  /** 0x0C OP_SET_EVENT_MASK (12B) */
  setEventMask(nodeId: number, eventMask: number, flags = 0, extra = 0): this {
    this.ensureCmd(12);
    this.writeRecordHeader(MasonBatchOpcode.OP_SET_EVENT_MASK, nodeId, flags, extra);
    this.cmdView.setUint32(this.cmdPos, eventMask >>> 0, true);
    this.cmdPos += 4;
    return this;
  }

  /** 0x0D OP_LAYOUT_ROOT (20B): availWidth/availHeight = -1 means unconstrained */
  layoutRoot(nodeId: number, availWidth = -1, availHeight = -1, dpiScale = 1, flags = 0, extra = 0): this {
    this.ensureCmd(20);
    this.writeRecordHeader(MasonBatchOpcode.OP_LAYOUT_ROOT, nodeId, flags, extra);
    this.cmdView.setFloat32(this.cmdPos, availWidth, true);
    this.cmdView.setFloat32(this.cmdPos + 4, availHeight, true);
    this.cmdView.setFloat32(this.cmdPos + 8, dpiScale, true);
    this.cmdPos += 12;
    return this;
  }

  /** 0x0E OP_SET_PSEUDO_STATE (12B) */
  setPseudoState(nodeId: number, pseudoMask: number, flags = 0, extra = 0): this {
    this.ensureCmd(12);
    this.writeRecordHeader(MasonBatchOpcode.OP_SET_PSEUDO_STATE, nodeId, flags, extra);
    this.cmdView.setUint16(this.cmdPos, pseudoMask & 0xffff, true);
    this.cmdView.setUint16(this.cmdPos + 2, 0, true);
    this.cmdPos += 4;
    return this;
  }

  /** 0x0F OP_SET_ARIA (20B) */
  setAria(nodeId: number, propId: MasonBatchAriaProp | number, value: string, flags = 0, extra = 0): this {
    const { offset, length } = this.internString(value);
    this.ensureCmd(20);
    this.writeRecordHeader(MasonBatchOpcode.OP_SET_ARIA, nodeId, flags, extra);
    this.cmdView.setUint16(this.cmdPos, propId & 0xffff, true);
    this.cmdView.setUint16(this.cmdPos + 2, 0, true);
    this.cmdView.setUint32(this.cmdPos + 4, offset >>> 0, true);
    this.cmdView.setUint32(this.cmdPos + 8, length >>> 0, true);
    this.cmdPos += 12;
    return this;
  }
}

export type DecodedBatchCommand =
  | { opcode: typeof MasonBatchOpcode.OP_CREATE_NODE; flags: number; extra: number; nodeId: number; kind: MasonBatchNodeKind; subkind: number; nodeFlags: number }
  | { opcode: typeof MasonBatchOpcode.OP_DESTROY_NODE; flags: number; extra: number; nodeId: number }
  | { opcode: typeof MasonBatchOpcode.OP_INSERT_CHILD; flags: number; extra: number; nodeId: number; childId: number; index: number }
  | { opcode: typeof MasonBatchOpcode.OP_REMOVE_CHILD; flags: number; extra: number; nodeId: number; childId: number }
  | { opcode: typeof MasonBatchOpcode.OP_WRITE_STYLE_BYTES; flags: number; extra: number; nodeId: number; styleOffset: number; bytes: Uint8Array }
  | { opcode: typeof MasonBatchOpcode.OP_COMMIT_STYLE; flags: number; extra: number; nodeId: number; stateLowLo: number; stateLowHi: number; stateHighLo: number; stateHighHi: number }
  | { opcode: typeof MasonBatchOpcode.OP_APPLY_CSS_DECLS; flags: number; extra: number; nodeId: number; strOffset: number; strLen: number; value: string }
  | { opcode: typeof MasonBatchOpcode.OP_SET_TEXT; flags: number; extra: number; nodeId: number; strOffset: number; strLen: number; value: string }
  | { opcode: typeof MasonBatchOpcode.OP_SET_IMAGE_SRC; flags: number; extra: number; nodeId: number; strOffset: number; strLen: number; value: string }
  | { opcode: typeof MasonBatchOpcode.OP_SET_SCROLL_OPTIONS; flags: number; extra: number; nodeId: number; scrollFlags: number; scrollX: number; scrollY: number; applyScrollTo: boolean }
  | { opcode: typeof MasonBatchOpcode.OP_SET_INPUT_PROP; flags: number; extra: number; nodeId: number; propId: MasonBatchInputProp; intVal: number; strOffset: number; strLen: number; value: string }
  | { opcode: typeof MasonBatchOpcode.OP_SET_EVENT_MASK; flags: number; extra: number; nodeId: number; eventMask: number }
  | { opcode: typeof MasonBatchOpcode.OP_LAYOUT_ROOT; flags: number; extra: number; nodeId: number; availWidth: number; availHeight: number; dpiScale: number }
  | { opcode: typeof MasonBatchOpcode.OP_SET_PSEUDO_STATE; flags: number; extra: number; nodeId: number; pseudoMask: number; reserved: number }
  | { opcode: typeof MasonBatchOpcode.OP_SET_ARIA; flags: number; extra: number; nodeId: number; propId: number; reserved: number; strOffset: number; strLen: number; value: string };

export interface DecodedMasonBatch {
  magic: number;
  version: number;
  reserved: number;
  commands: DecodedBatchCommand[];
}

function readBlobString(strings: Uint8Array, offset: number, length: number): string {
  if (offset < 0 || length < 0 || offset + length > strings.byteLength) {
    throw new RangeError(`MasonBatch string slice [${offset}..${offset + length}] exceeds string blob length ${strings.byteLength}`);
  }
  if (length === 0) return '';
  return decodeUtf8(strings.subarray(offset, offset + length));
}

/** Verifier / round-trip decoder for `MASON_BATCH_PROTOCOL v1`. */
export function decodeMasonBatch(commands: Uint8Array, strings: Uint8Array = new Uint8Array(0)): DecodedMasonBatch {
  if (commands.byteLength < MASON_BATCH_HEADER_SIZE) {
    throw new Error(`MasonBatch buffer too small: ${commands.byteLength} bytes`);
  }
  if ((commands.byteLength & 3) !== 0) {
    throw new Error(`MasonBatch buffer length ${commands.byteLength} is not 4-byte aligned`);
  }
  const view = new DataView(commands.buffer, commands.byteOffset, commands.byteLength);
  const magic = view.getUint32(0, true);
  if (magic !== MASON_BATCH_MAGIC) {
    throw new Error(`Invalid MasonBatch magic: 0x${magic.toString(16)}`);
  }
  const version = view.getUint16(4, true);
  if (version !== MASON_BATCH_VERSION) {
    throw new Error(`Unsupported MasonBatch version: ${version}`);
  }
  const reserved = view.getUint16(6, true);

  const out: DecodedBatchCommand[] = [];
  let pos = MASON_BATCH_HEADER_SIZE;
  const need = (n: number, op: number) => {
    if (pos + n > commands.byteLength) {
      throw new RangeError(`Truncated MasonBatch record for opcode 0x${op.toString(16)} at offset ${pos}`);
    }
  };

  while (pos < commands.byteLength) {
    if ((pos & 3) !== 0) {
      throw new Error(`Unaligned MasonBatch record at offset ${pos}`);
    }
    need(8, 0);
    const opcode = view.getUint8(pos) as MasonBatchOpcode;
    const flags = view.getUint8(pos + 1);
    const extra = view.getUint16(pos + 2, true);
    const nodeId = view.getUint32(pos + 4, true);
    pos += 8;

    switch (opcode) {
      case MasonBatchOpcode.OP_CREATE_NODE: {
        need(4, opcode);
        const kind = view.getUint8(pos) as MasonBatchNodeKind;
        const subkind = view.getUint8(pos + 1);
        const nodeFlags = view.getUint16(pos + 2, true);
        pos += 4;
        out.push({ opcode, flags, extra, nodeId, kind, subkind, nodeFlags });
        break;
      }
      case MasonBatchOpcode.OP_DESTROY_NODE: {
        out.push({ opcode, flags, extra, nodeId });
        break;
      }
      case MasonBatchOpcode.OP_INSERT_CHILD: {
        need(8, opcode);
        const childId = view.getUint32(pos, true);
        const index = view.getInt32(pos + 4, true);
        pos += 8;
        out.push({ opcode, flags, extra, nodeId, childId, index });
        break;
      }
      case MasonBatchOpcode.OP_REMOVE_CHILD: {
        need(4, opcode);
        const childId = view.getUint32(pos, true);
        pos += 4;
        out.push({ opcode, flags, extra, nodeId, childId });
        break;
      }
      case MasonBatchOpcode.OP_WRITE_STYLE_BYTES: {
        need(4, opcode);
        const styleOffset = view.getUint16(pos, true);
        const byteLen = view.getUint16(pos + 2, true);
        pos += 4;
        validateStyleWriteRange(styleOffset, byteLen);
        const padded = align4(byteLen);
        need(padded, opcode);
        const bytes = commands.slice(pos, pos + byteLen);
        pos += padded;
        out.push({ opcode, flags, extra, nodeId, styleOffset, bytes });
        break;
      }
      case MasonBatchOpcode.OP_COMMIT_STYLE: {
        need(16, opcode);
        const stateLowLo = view.getUint32(pos, true);
        const stateLowHi = view.getUint32(pos + 4, true);
        const stateHighLo = view.getUint32(pos + 8, true);
        const stateHighHi = view.getUint32(pos + 12, true);
        pos += 16;
        out.push({ opcode, flags, extra, nodeId, stateLowLo, stateLowHi, stateHighLo, stateHighHi });
        break;
      }
      case MasonBatchOpcode.OP_APPLY_CSS_DECLS:
      case MasonBatchOpcode.OP_SET_TEXT:
      case MasonBatchOpcode.OP_SET_IMAGE_SRC: {
        need(8, opcode);
        const strOffset = view.getUint32(pos, true);
        const strLen = view.getUint32(pos + 4, true);
        pos += 8;
        const value = readBlobString(strings, strOffset, strLen);
        out.push({ opcode, flags, extra, nodeId, strOffset, strLen, value });
        break;
      }
      case MasonBatchOpcode.OP_SET_SCROLL_OPTIONS: {
        need(12, opcode);
        const scrollFlags = view.getUint32(pos, true);
        const scrollX = view.getFloat32(pos + 4, true);
        const scrollY = view.getFloat32(pos + 8, true);
        pos += 12;
        out.push({ opcode, flags, extra, nodeId, scrollFlags, scrollX, scrollY, applyScrollTo: (extra & MasonBatchScrollExtra.ApplyScrollTo) !== 0 });
        break;
      }
      case MasonBatchOpcode.OP_SET_INPUT_PROP: {
        need(12, opcode);
        const propId = view.getUint16(pos, true) as MasonBatchInputProp;
        const intVal = view.getUint16(pos + 2, true);
        const strOffset = view.getUint32(pos + 4, true);
        const strLen = view.getUint32(pos + 8, true);
        pos += 12;
        const value = readBlobString(strings, strOffset, strLen);
        out.push({ opcode, flags, extra, nodeId, propId, intVal, strOffset, strLen, value });
        break;
      }
      case MasonBatchOpcode.OP_SET_EVENT_MASK: {
        need(4, opcode);
        const eventMask = view.getUint32(pos, true);
        pos += 4;
        out.push({ opcode, flags, extra, nodeId, eventMask });
        break;
      }
      case MasonBatchOpcode.OP_LAYOUT_ROOT: {
        need(12, opcode);
        const availWidth = view.getFloat32(pos, true);
        const availHeight = view.getFloat32(pos + 4, true);
        const dpiScale = view.getFloat32(pos + 8, true);
        pos += 12;
        out.push({ opcode, flags, extra, nodeId, availWidth, availHeight, dpiScale });
        break;
      }
      case MasonBatchOpcode.OP_SET_PSEUDO_STATE: {
        need(4, opcode);
        const pseudoMask = view.getUint16(pos, true);
        const pseudoReserved = view.getUint16(pos + 2, true);
        pos += 4;
        out.push({ opcode, flags, extra, nodeId, pseudoMask, reserved: pseudoReserved });
        break;
      }
      case MasonBatchOpcode.OP_SET_ARIA: {
        need(12, opcode);
        const propId = view.getUint16(pos, true);
        const ariaReserved = view.getUint16(pos + 2, true);
        const strOffset = view.getUint32(pos + 4, true);
        const strLen = view.getUint32(pos + 8, true);
        pos += 12;
        const value = readBlobString(strings, strOffset, strLen);
        out.push({ opcode, flags, extra, nodeId, propId, reserved: ariaReserved, strOffset, strLen, value });
        break;
      }
      default:
        throw new Error(`Unknown MasonBatch opcode: 0x${(opcode as number).toString(16)}`);
    }
  }

  return { magic, version, reserved, commands: out };
}
