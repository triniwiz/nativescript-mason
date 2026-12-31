import { describe, expect, it } from 'vitest';
import {
  decodeMasonBatch,
  decodeUtf8Fallback,
  MASON_BATCH_HEADER_SIZE,
  MASON_BATCH_MAGIC,
  MASON_BATCH_VERSION,
  MasonBatchAriaProp,
  MasonBatchEncoder,
  MasonBatchEventMask,
  MasonBatchInputProp,
  MasonBatchNodeFlag,
  MasonBatchNodeKind,
  MasonBatchOpcode,
  MasonBatchScrollExtra,
  MasonBatchScrollFlag,
} from './batch-encoder';

describe('MASON_BATCH_PROTOCOL v1 encoder & decoder', () => {
  it('writes the locked 8-byte header ("MBAT" magic, version 1, reserved 0)', () => {
    const enc = new MasonBatchEncoder();
    const { commands, strings, commandCount } = enc.finish();
    expect(commandCount).toBe(0);
    expect(commands.byteLength).toBe(MASON_BATCH_HEADER_SIZE);
    expect(strings.byteLength).toBe(0);

    const view = new DataView(commands.buffer, commands.byteOffset, commands.byteLength);
    expect(view.getUint32(0, true)).toBe(MASON_BATCH_MAGIC);
    expect(view.getUint16(4, true)).toBe(MASON_BATCH_VERSION);
    expect(view.getUint16(6, true)).toBe(0);

    const decoded = decodeMasonBatch(commands, strings);
    expect(decoded).toEqual({
      magic: 0x4d424154,
      version: 1,
      reserved: 0,
      commands: [],
    });
  });

  it('encodes and round-trip decodes all 15 opcodes with exact wire byte sizes', () => {
    const enc = new MasonBatchEncoder();

    const startLen = enc.byteLength;
    expect(startLen).toBe(8);

    // 0x01 OP_CREATE_NODE (12B)
    enc.createNode(1, MasonBatchNodeKind.View, 0, MasonBatchNodeFlag.None);
    expect(enc.byteLength).toBe(8 + 12);

    enc.createNode(2, MasonBatchNodeKind.Text, 3, MasonBatchNodeFlag.IsAnonymous);
    expect(enc.byteLength).toBe(20 + 12);

    // 0x02 OP_DESTROY_NODE (8B)
    enc.destroyNode(99);
    expect(enc.byteLength).toBe(32 + 8);

    // 0x03 OP_INSERT_CHILD (16B)
    enc.insertChild(1, 2, -1);
    expect(enc.byteLength).toBe(40 + 16);

    // 0x04 OP_REMOVE_CHILD (12B)
    enc.removeChild(1, 2);
    expect(enc.byteLength).toBe(56 + 12);

    // 0x05 OP_WRITE_STYLE_BYTES (12B + align4(5) = 20B)
    const sampleBytes = new Uint8Array([0x01, 0x02, 0x03, 0x04, 0x05]);
    enc.writeStyleBytes(1, 13, sampleBytes);
    expect(enc.byteLength).toBe(68 + 20);

    // 0x06 OP_COMMIT_STYLE (24B)
    enc.commitStyle(1, 0x11223344, 0x55667788, 0x99aabbcc, 0xddeeff00);
    expect(enc.byteLength).toBe(88 + 24);

    // 0x07 OP_APPLY_CSS_DECLS (16B)
    enc.applyCssDecls(1, 'background: linear-gradient(red, blue);');
    expect(enc.byteLength).toBe(112 + 16);

    // 0x08 OP_SET_TEXT (16B)
    enc.setText(2, 'Hello 🌍 Mason!');
    expect(enc.byteLength).toBe(128 + 16);

    // 0x09 OP_SET_IMAGE_SRC (16B)
    enc.setImageSrc(3, 'https://example.com/logo.webp');
    expect(enc.byteLength).toBe(144 + 16);

    // 0x0A OP_SET_SCROLL_OPTIONS (20B)
    enc.setScrollOptions(4, MasonBatchScrollFlag.ScrollY | MasonBatchScrollFlag.ShowIndicator, 12.5, 240.25, true);
    expect(enc.byteLength).toBe(160 + 20);

    // 0x0B OP_SET_INPUT_PROP (20B)
    enc.setInputProp(6, MasonBatchInputProp.Placeholder, 0, 'Enter name');
    expect(enc.byteLength).toBe(180 + 20);
    enc.setInputProp(6, MasonBatchInputProp.MaxLength, 128);
    expect(enc.byteLength).toBe(200 + 20);

    // 0x0C OP_SET_EVENT_MASK (12B)
    enc.setEventMask(1, MasonBatchEventMask.TapClick | MasonBatchEventMask.Pointer | MasonBatchEventMask.Key);
    expect(enc.byteLength).toBe(220 + 12);

    // 0x0D OP_LAYOUT_ROOT (20B)
    enc.layoutRoot(1, 390, -1, 3);
    expect(enc.byteLength).toBe(232 + 20);

    // 0x0E OP_SET_PSEUDO_STATE (12B)
    enc.setPseudoState(1, 0x0007);
    expect(enc.byteLength).toBe(252 + 12);

    // 0x0F OP_SET_ARIA (20B)
    enc.setAria(1, MasonBatchAriaProp.ValueText, 'Submit button');
    expect(enc.byteLength).toBe(264 + 20);

    const { commands, strings, commandCount } = enc.finish();
    expect(commandCount).toBe(17);
    expect(commands.byteLength % 4).toBe(0);

    const decoded = decodeMasonBatch(commands, strings);
    expect(decoded.commands).toHaveLength(17);

    expect(decoded.commands[0]).toMatchObject({ opcode: MasonBatchOpcode.OP_CREATE_NODE, nodeId: 1, kind: MasonBatchNodeKind.View, subkind: 0, nodeFlags: 0 });
    expect(decoded.commands[1]).toMatchObject({ opcode: MasonBatchOpcode.OP_CREATE_NODE, nodeId: 2, kind: MasonBatchNodeKind.Text, subkind: 3, nodeFlags: 1 });
    expect(decoded.commands[2]).toMatchObject({ opcode: MasonBatchOpcode.OP_DESTROY_NODE, nodeId: 99 });
    expect(decoded.commands[3]).toMatchObject({ opcode: MasonBatchOpcode.OP_INSERT_CHILD, nodeId: 1, childId: 2, index: -1 });
    expect(decoded.commands[4]).toMatchObject({ opcode: MasonBatchOpcode.OP_REMOVE_CHILD, nodeId: 1, childId: 2 });
    expect(decoded.commands[5]).toMatchObject({ opcode: MasonBatchOpcode.OP_WRITE_STYLE_BYTES, nodeId: 1, styleOffset: 13 });
    expect(Array.from((decoded.commands[5] as any).bytes)).toEqual([1, 2, 3, 4, 5]);
    expect(decoded.commands[6]).toMatchObject({
      opcode: MasonBatchOpcode.OP_COMMIT_STYLE,
      nodeId: 1,
      stateLowLo: 0x11223344,
      stateLowHi: 0x55667788,
      stateHighLo: 0x99aabbcc,
      stateHighHi: 0xddeeff00,
    });
    expect(decoded.commands[7]).toMatchObject({ opcode: MasonBatchOpcode.OP_APPLY_CSS_DECLS, nodeId: 1, value: 'background: linear-gradient(red, blue);' });
    expect(decoded.commands[8]).toMatchObject({ opcode: MasonBatchOpcode.OP_SET_TEXT, nodeId: 2, value: 'Hello 🌍 Mason!' });
    expect(decoded.commands[9]).toMatchObject({ opcode: MasonBatchOpcode.OP_SET_IMAGE_SRC, nodeId: 3, value: 'https://example.com/logo.webp' });
    expect(decoded.commands[10]).toMatchObject({
      opcode: MasonBatchOpcode.OP_SET_SCROLL_OPTIONS,
      nodeId: 4,
      scrollFlags: MasonBatchScrollFlag.ScrollY | MasonBatchScrollFlag.ShowIndicator,
      scrollX: 12.5,
      scrollY: 240.25,
      applyScrollTo: true,
    });
    expect(decoded.commands[11]).toMatchObject({ opcode: MasonBatchOpcode.OP_SET_INPUT_PROP, nodeId: 6, propId: MasonBatchInputProp.Placeholder, intVal: 0, value: 'Enter name' });
    expect(decoded.commands[12]).toMatchObject({ opcode: MasonBatchOpcode.OP_SET_INPUT_PROP, nodeId: 6, propId: MasonBatchInputProp.MaxLength, intVal: 128, strLen: 0, value: '' });
    expect(decoded.commands[13]).toMatchObject({ opcode: MasonBatchOpcode.OP_SET_EVENT_MASK, nodeId: 1, eventMask: MasonBatchEventMask.TapClick | MasonBatchEventMask.Pointer | MasonBatchEventMask.Key });
    expect(decoded.commands[14]).toMatchObject({ opcode: MasonBatchOpcode.OP_LAYOUT_ROOT, nodeId: 1, availWidth: 390, availHeight: -1, dpiScale: 3 });
    expect(decoded.commands[15]).toMatchObject({ opcode: MasonBatchOpcode.OP_SET_PSEUDO_STATE, nodeId: 1, pseudoMask: 0x0007, reserved: 0 });
    expect(decoded.commands[16]).toMatchObject({ opcode: MasonBatchOpcode.OP_SET_ARIA, nodeId: 1, propId: MasonBatchAriaProp.ValueText, reserved: 0, value: 'Submit button' });
  });

  it('pins shared MasonBatchAriaProp numbering 1..12', () => {
    expect(MasonBatchAriaProp.Label).toBe(1);
    expect(MasonBatchAriaProp.Role).toBe(2);
    expect(MasonBatchAriaProp.Checked).toBe(3);
    expect(MasonBatchAriaProp.Disabled).toBe(4);
    expect(MasonBatchAriaProp.Expanded).toBe(5);
    expect(MasonBatchAriaProp.Hidden).toBe(6);
    expect(MasonBatchAriaProp.Selected).toBe(7);
    expect(MasonBatchAriaProp.Live).toBe(8);
    expect(MasonBatchAriaProp.ValueMin).toBe(9);
    expect(MasonBatchAriaProp.ValueMax).toBe(10);
    expect(MasonBatchAriaProp.ValueNow).toBe(11);
    expect(MasonBatchAriaProp.ValueText).toBe(12);

    const enc = new MasonBatchEncoder();
    enc.setAria(1, MasonBatchAriaProp.Label, 'Save');
    enc.setAria(1, MasonBatchAriaProp.Role, 'button');
    enc.setAria(1, MasonBatchAriaProp.Checked, 'true');
    enc.setAria(1, MasonBatchAriaProp.Disabled, 'false');
    enc.setAria(1, MasonBatchAriaProp.Expanded, 'true');
    enc.setAria(1, MasonBatchAriaProp.Hidden, 'false');
    enc.setAria(1, MasonBatchAriaProp.Selected, 'true');
    enc.setAria(1, MasonBatchAriaProp.Live, 'polite');
    enc.setAria(1, MasonBatchAriaProp.ValueMin, '0');
    enc.setAria(1, MasonBatchAriaProp.ValueMax, '100');
    enc.setAria(1, MasonBatchAriaProp.ValueNow, '50');
    enc.setAria(1, MasonBatchAriaProp.ValueText, '50%');
    const { commands, strings } = enc.finish();
    const decoded = decodeMasonBatch(commands, strings);
    expect(decoded.commands.map((c: any) => c.propId)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
  });

  it('pads OP_WRITE_STYLE_BYTES to 4-byte alignment with zero bytes for lengths 0..9, 320, and 596', () => {
    const enc = new MasonBatchEncoder(64, 64);
    const cases: Array<{ offset: number; len: number }> = [
      ...[0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map((len, i) => ({ offset: i * 4, len })),
      { offset: 0, len: 320 },
      { offset: 324, len: 596 },
    ];
    for (let i = 0; i < cases.length; i++) {
      const { offset, len } = cases[i];
      const payload = new Uint8Array(len);
      for (let j = 0; j < len; j++) payload[j] = (j + 1) & 0xff;
      enc.writeStyleBytes(100 + i, offset, payload);
      expect(enc.byteLength % 4).toBe(0);
    }

    const { commands, strings } = enc.finish();
    const decoded = decodeMasonBatch(commands, strings);
    expect(decoded.commands).toHaveLength(cases.length);
    for (let i = 0; i < cases.length; i++) {
      const cmd = decoded.commands[i];
      expect(cmd.opcode).toBe(MasonBatchOpcode.OP_WRITE_STYLE_BYTES);
      if (cmd.opcode === MasonBatchOpcode.OP_WRITE_STYLE_BYTES) {
        expect(cmd.styleOffset).toBe(cases[i].offset);
        expect(cmd.bytes.byteLength).toBe(cases[i].len);
        for (let j = 0; j < cases[i].len; j++) {
          expect(cmd.bytes[j]).toBe((j + 1) & 0xff);
        }
      }
    }
  });

  it('deduplicates identical strings in the string slab and resets cleanly across frames', () => {
    const enc = new MasonBatchEncoder(64, 16);
    enc.setText(1, 'Repeated label');
    enc.setText(2, 'Repeated label');
    enc.setAria(3, 1, 'Repeated label');
    enc.setText(4, 'Unique 文字列');

    const first = enc.finish();
    const decoded = decodeMasonBatch(first.commands, first.strings);
    const c0 = decoded.commands[0] as any;
    const c1 = decoded.commands[1] as any;
    const c2 = decoded.commands[2] as any;
    const c3 = decoded.commands[3] as any;
    expect(c0.strOffset).toBe(c1.strOffset);
    expect(c0.strOffset).toBe(c2.strOffset);
    expect(c0.strLen).toBe(c1.strLen);
    expect(c3.value).toBe('Unique 文字列');
    expect(first.strings.byteLength).toBe(c0.strLen + c3.strLen);

    enc.reset();
    expect(enc.commandCount).toBe(0);
    expect(enc.byteLength).toBe(MASON_BATCH_HEADER_SIZE);
    expect(enc.stringByteLength).toBe(0);
    enc.createNode(10, MasonBatchNodeKind.Foreign);
    const second = enc.finish();
    expect(decodeMasonBatch(second.commands, second.strings).commands).toHaveLength(1);
  });

  it('rejects malformed headers, unaligned buffers, truncated records, and out-of-bounds strings', () => {
    expect(() => decodeMasonBatch(new Uint8Array(4))).toThrow(/too small/i);
    expect(() => decodeMasonBatch(new Uint8Array(10))).toThrow(/4-byte aligned/i);

    const badMagic = new Uint8Array(8);
    expect(() => decodeMasonBatch(badMagic)).toThrow(/magic/i);

    const badVersion = new Uint8Array(8);
    const bv = new DataView(badVersion.buffer);
    bv.setUint32(0, MASON_BATCH_MAGIC, true);
    bv.setUint16(4, 2, true);
    expect(() => decodeMasonBatch(badVersion)).toThrow(/version/i);

    const enc = new MasonBatchEncoder();
    enc.setText(1, 'hello');
    const { commands } = enc.finish();
    expect(() => decodeMasonBatch(commands, new Uint8Array(2))).toThrow(/exceeds string blob/i);
    expect(() => decodeMasonBatch(commands.subarray(0, commands.byteLength - 4), new Uint8Array(10))).toThrow(/Truncated/i);
  });

  it('rejects out-of-bounds style writes and REF_COUNT [320..324) overlap in encoder and decoder', () => {
    const enc = new MasonBatchEncoder();
    expect(() => enc.writeStyleBytes(1, -1, new Uint8Array(1))).toThrow(RangeError);
    expect(() => enc.writeStyleBytes(1, 918, new Uint8Array(4))).toThrow(RangeError);
    expect(() => enc.writeStyleBytes(1, 0, new Uint8Array(65536))).toThrow(RangeError);
    expect(() => enc.writeStyleBytes(1, 320, new Uint8Array(4))).toThrow(RangeError);
    expect(() => enc.writeStyleBytes(1, 318, new Uint8Array(4))).toThrow(RangeError);
    expect(() => enc.writeStyleBytes(1, 322, new Uint8Array(4))).toThrow(RangeError);
    expect(() => enc.writeStyleBytes(1, 0, new Uint8Array(920))).toThrow(RangeError);

    // Adjacent non-overlapping writes [316..320) and [324..328) and zero-length at 320 are allowed.
    enc.writeStyleBytes(1, 316, new Uint8Array(4));
    enc.writeStyleBytes(1, 320, new Uint8Array(0));
    enc.writeStyleBytes(1, 324, new Uint8Array(4));
    expect(decodeMasonBatch(enc.finish().commands).commands).toHaveLength(3);

    // Raw decoder rejects OOB styleOffset+byteLen > 920 and REF_COUNT overlap.
    const makeRawStyleWrite = (offset: number, len: number) => {
      const padded = (len + 3) & ~3;
      const buf = new Uint8Array(8 + 12 + padded);
      const dv = new DataView(buf.buffer);
      dv.setUint32(0, MASON_BATCH_MAGIC, true);
      dv.setUint16(4, MASON_BATCH_VERSION, true);
      dv.setUint8(8, MasonBatchOpcode.OP_WRITE_STYLE_BYTES);
      dv.setUint32(12, 1, true);
      dv.setUint16(16, offset, true);
      dv.setUint16(18, len, true);
      return buf;
    };
    expect(() => decodeMasonBatch(makeRawStyleWrite(918, 4))).toThrow(RangeError);
    expect(() => decodeMasonBatch(makeRawStyleWrite(320, 4))).toThrow(RangeError);
    expect(() => decodeMasonBatch(makeRawStyleWrite(319, 2))).toThrow(RangeError);
  });

  it('validates setInputProp intVal uint16 bounds', () => {
    const enc = new MasonBatchEncoder();
    expect(() => enc.setInputProp(1, MasonBatchInputProp.MaxLength, -1)).toThrow(RangeError);
    expect(() => enc.setInputProp(1, MasonBatchInputProp.MaxLength, 70000)).toThrow(RangeError);
    expect(() => enc.setInputProp(1, MasonBatchInputProp.MaxLength, 1.5)).toThrow(RangeError);
    enc.setInputProp(1, MasonBatchInputProp.MaxLength, 0xffff);
    expect((decodeMasonBatch(enc.finish().commands).commands[0] as any).intVal).toBe(0xffff);
  });

  it('rejects out-of-bounds zero-length string offsets and invalid UTF-8 bytes in decodeMasonBatch and decodeUtf8Fallback', () => {
    // strOffset=10, strLen=0 with strings.byteLength=2 must throw RangeError.
    const bufZeroStr = new Uint8Array(8 + 16);
    const dv = new DataView(bufZeroStr.buffer);
    dv.setUint32(0, MASON_BATCH_MAGIC, true);
    dv.setUint16(4, MASON_BATCH_VERSION, true);
    dv.setUint8(8, MasonBatchOpcode.OP_SET_TEXT);
    dv.setUint32(12, 1, true);
    dv.setUint32(16, 10, true);
    dv.setUint32(20, 0, true);
    expect(() => decodeMasonBatch(bufZeroStr, new Uint8Array([0x68, 0x69]))).toThrow(RangeError);

    // strOffset=2, strLen=0 with strings.byteLength=2 is valid.
    dv.setUint32(16, 2, true);
    expect((decodeMasonBatch(bufZeroStr, new Uint8Array([0x68, 0x69])).commands[0] as any).value).toBe('');

    // Invalid UTF-8 [0xff, 0xfe] throws TypeError.
    const enc = new MasonBatchEncoder();
    enc.setText(1, 'ab');
    const { commands } = enc.finish();
    expect(() => decodeMasonBatch(commands, new Uint8Array([0xff, 0xfe]))).toThrow(TypeError);

    // Fallback UTF-8 decoder round-trips multi-byte UTF-8 and rejects malformed inputs.
    const valid = new TextEncoder().encode('Hello 🌍 文字列 café');
    expect(decodeUtf8Fallback(valid)).toBe('Hello 🌍 文字列 café');
    expect(() => decodeUtf8Fallback(new Uint8Array([0xff, 0xfe]))).toThrow(TypeError);
    expect(() => decodeUtf8Fallback(new Uint8Array([0xc2]))).toThrow(TypeError);
    expect(() => decodeUtf8Fallback(new Uint8Array([0xe2, 0x82]))).toThrow(TypeError);
    expect(() => decodeUtf8Fallback(new Uint8Array([0xf0, 0x9f, 0x8c]))).toThrow(TypeError);
    expect(() => decodeUtf8Fallback(new Uint8Array([0xe0, 0x80, 0x80]))).toThrow(TypeError); // overlong
    expect(() => decodeUtf8Fallback(new Uint8Array([0xed, 0xa0, 0x80]))).toThrow(TypeError); // surrogate
    expect(() => decodeUtf8Fallback(new Uint8Array([0xf4, 0x90, 0x80, 0x80]))).toThrow(TypeError); // > U+10FFFF
  });

  it('exposes all 8 protocol constant maps as runtime objects (no const enum erasure)', () => {
    expect(Object.keys(MasonBatchOpcode).length).toBe(15);
    expect(Object.keys(MasonBatchNodeKind).length).toBe(12);
    expect(Object.keys(MasonBatchNodeFlag).length).toBe(2);
    expect(Object.keys(MasonBatchScrollFlag).length).toBe(4);
    expect(Object.keys(MasonBatchScrollExtra).length).toBe(2);
    expect(Object.keys(MasonBatchInputProp).length).toBe(9);
    expect(Object.keys(MasonBatchEventMask).length).toBe(9);
    expect(Object.keys(MasonBatchAriaProp).length).toBe(12);
  });
});
