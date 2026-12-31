// Generates StyleKeys (style buffer byte offsets) and StateKeys (dirty-mask bits)
// for every language from style-keys.schema, plus the value-type codes the slots share.
//
//   node tools/scripts/style-keys/generate.mjs           rewrite the generated blocks
//   node tools/scripts/style-keys/generate.mjs --check   exit 1 when one is stale
//
// A generated block sits between `<style-keys:NAME>` and `</style-keys:NAME>`
// marker comments; everything outside the markers is hand-written and untouched.
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '../../..');
const SCHEMA = resolve(here, 'style-keys.schema');
const SCHEMA_REL = relative(root, SCHEMA).replaceAll('\\', '/');

const SIZES = { u8: 1, i8: 1, i32: 4, u32: 4, f32: 4, i64: 8 };
const LANGS = ['rust', 'kotlin', 'swift', 'ts', 'cpp'];
// [codes] types per language: rust, kotlin, swift, cpp.
const CODE_TYPES = { i8: ['i8', 'Byte', 'Int8', 'int8_t'], u8: ['u8', 'UByte', 'UInt8', 'uint8_t'], i32: ['i32', 'Int', 'Int32', 'int32_t'] };

export function parseSchema(text) {
  const style = [];
  const state = [];
  const codes = [];
  let section = null;
  let offset = 0;
  let bit = 0;
  const fail = (line, msg) => {
    throw new Error(`${SCHEMA_REL}:${line}: ${msg}`);
  };

  text.split('\n').forEach((raw, i) => {
    const line = i + 1;
    const hash = raw.indexOf('#');
    const body = (hash >= 0 ? raw.slice(0, hash) : raw).trim();
    const comment = hash >= 0 ? raw.slice(hash + 1).trim() : '';
    const header = /^\[(\w+)\]$/.exec(body);
    if (header) {
      section = header[1];
      if (!['style', 'state', 'codes'].includes(section)) fail(line, `unknown section [${section}]`);
      return;
    }
    const list = { style, state, codes }[section];
    if (!list) return;
    // Blank lines and whole-line comments become section breaks in the output.
    if (!body) {
      list.push({ kind: comment ? 'comment' : 'blank', text: comment });
      return;
    }
    const tokens = body.split(/\s+/);
    const name = tokens.shift();
    if (!/^[A-Z][A-Z0-9_]*$/.test(name)) fail(line, `bad name "${name}"`);

    if (section === 'codes') {
      const [type, value, ...rest] = tokens;
      if (!CODE_TYPES[type]) fail(line, `${name}: unknown type "${type}"`);
      if (!/^-?\d+$/.test(value ?? '') || rest.length) fail(line, `${name}: expected "${name} ${type} <integer>"`);
      codes.push({ kind: 'code', name, type, value: Number(value), comment, line });
    } else if (section === 'style') {
      const type = tokens.shift();
      const bytes = /^bytes\((\d+)\)$/.exec(type ?? '');
      const size = bytes ? Number(bytes[1]) : SIZES[type];
      if (!size) fail(line, `${name}: unknown type "${type}"`);
      for (const t of tokens) {
        const pin = /^@(\d+)$/.exec(t);
        if (!pin) fail(line, `${name}: unexpected "${t}"`);
        const at = Number(pin[1]);
        if (at < offset) fail(line, `${name}: @${at} overlaps the previous field (next free byte is ${offset})`);
        offset = at;
      }
      style.push({ kind: 'field', name, type, size, offset, comment, line });
      offset += size;
    } else {
      const names = {};
      for (const t of tokens) {
        const pin = /^@(\d+)$/.exec(t);
        if (pin) {
          if (Number(pin[1]) < bit) fail(line, `${name}: @${pin[1]} reuses an earlier bit`);
          bit = Number(pin[1]);
          continue;
        }
        const rename = /^(\w+)=(-|\w+)$/.exec(t);
        if (!rename || !LANGS.includes(rename[1])) fail(line, `${name}: unexpected "${t}"`);
        names[rename[1]] = rename[2];
      }
      if (bit > 127) fail(line, `${name}: bit ${bit} does not fit the 128-bit mask`);
      state.push({ kind: 'bit', name, bit, names, comment, line });
      bit += 1;
    }
  });

  const seen = new Map();
  for (const entry of [...style, ...state, ...codes]) {
    if (!entry.name) continue;
    const key = `${entry.kind}:${entry.name}`;
    if (seen.has(key)) fail(entry.line, `${entry.name} is already defined on line ${seen.get(key)}`);
    seen.set(key, entry.line);
  }

  // The style arena packs buffers back to back and reads them as 8-byte aligned.
  return { style, state, codes, bufferSize: Math.ceil(offset / 8) * 8 };
}

const camel = (name) => name.toLowerCase().replace(/_([a-z0-9])/g, (_, c) => c.toUpperCase());
// C++ uses kPascalCase: Win32 headers define SCREAMING macros (`OVERFLOW`, `FLOAT`).
const cppName = (name) => `k${camel(name).replace(/^./, (c) => c.toUpperCase())}`;

function stateName(entry, lang) {
  const override = entry.names[lang];
  if (override === '-') return null;
  if (override) return override;
  if (lang === 'swift') return camel(entry.name);
  if (lang === 'cpp') return cppName(entry.name);
  return entry.name;
}

function fieldNote(field) {
  const parts = [];
  if (field.size > 1) parts.push(`${field.type} (${field.offset}-${field.offset + field.size - 1})`);
  if (field.comment) parts.push(field.comment);
  return parts.join(', ');
}

// Renders a section, one line per entry, under one comment style.
function lines(entries, comment, render) {
  const out = [];
  for (const entry of entries) {
    if (entry.kind === 'blank') {
      if (out.length && out[out.length - 1] !== '') out.push('');
    } else if (entry.kind === 'comment') {
      out.push(`${comment} ${entry.text}`);
    } else {
      const text = render(entry);
      if (text == null) continue;
      const note = entry.kind === 'field' ? fieldNote(entry) : entry.comment;
      out.push(note ? `${text} ${comment} ${note}` : text);
    }
  }
  while (out[out.length - 1] === '') out.pop();
  return out;
}

// Lines up trailing comments across consecutive commented lines, as rustfmt does.
function alignComments(out, comment) {
  const marker = ` ${comment} `;
  const result = [...out];
  let start = 0;
  while (start < result.length) {
    if (!result[start].includes(marker) || result[start].startsWith(comment)) {
      start++;
      continue;
    }
    let end = start;
    while (end < result.length && result[end].includes(marker) && !result[end].startsWith(comment)) end++;
    const parts = result.slice(start, end).map((line) => {
      const i = line.indexOf(marker);
      return [line.slice(0, i), line.slice(i + 1)];
    });
    const width = Math.max(...parts.map(([code]) => code.length));
    parts.forEach(([code, note], k) => (result[start + k] = `${code.padEnd(width)} ${note}`));
    start = end;
  }
  return result;
}

// [codes] entries, then a blank line when there are any.
function codeLines(s, render) {
  const out = lines(s.codes, '//', render);
  return out.length ? [...out, ''] : out;
}
const codeType = (c, lang) => CODE_TYPES[c.type][['rust', 'kotlin', 'swift', 'cpp'].indexOf(lang)];

const RENDER = {
  'rust:codes': (s) => alignComments(lines(s.codes, '//', (c) => `pub const ${c.name}: ${codeType(c, 'rust')} = ${c.value};`), '//'),
  'rust:offsets': (s) => alignComments(lines(s.style, '//', (f) => `${f.name} = ${f.offset},`), '//'),
  'rust:state': (s) => alignComments(lines(s.state, '//', (b) => `const ${stateName(b, 'rust')} = 1u128 << ${b.bit};`), '//'),
  'rust:size': (s) => [`pub const STYLE_BUFFER_SIZE: usize = ${s.bufferSize};`],

  'kotlin:offsets': (s) => [`const val STYLE_BUFFER_SIZE = ${s.bufferSize}`, '', ...codeLines(s, (c) => `const val ${c.name}: ${codeType(c, 'kotlin')} = ${c.value}`), ...lines(s.style, '//', (f) => `const val ${f.name} = ${f.offset}`)],
  'kotlin:state': (s) => lines(s.state, '//', (b) => (stateName(b, 'kotlin') ? `val ${stateName(b, 'kotlin')} = flag(${b.bit})` : null)),

  'swift:offsets': (s) => [`public static let STYLE_BUFFER_SIZE = ${s.bufferSize}`, '', ...codeLines(s, (c) => `public static let ${c.name}: ${codeType(c, 'swift')} = ${c.value}`), ...lines(s.style, '//', (f) => `public static let ${f.name} = ${f.offset}`)],
  'swift:state': (s) => lines(s.state, '//', (b) => (stateName(b, 'swift') ? `public static let ${stateName(b, 'swift')} = StateKeys(${b.bit})` : null)),

  'ts:offsets': (s) => [`STYLE_BUFFER_SIZE = ${s.bufferSize},`, '', ...codeLines(s, (c) => `${c.name} = ${c.value},`), ...lines(s.style, '//', (f) => `${f.name} = ${f.offset},`)],
  'ts:state': (s) => lines(s.state, '//', (b) => (stateName(b, 'ts') ? `static readonly ${stateName(b, 'ts')} = StateKeys.flag(${b.bit});` : null)),
};

const NATIVE = 'packages/nativescript-masonkit/src-native';
const REGIONS = [
  { file: 'crates/mason-core/src/style/mod.rs', blocks: ['rust:offsets', 'rust:state'] },
  { file: 'crates/mason-core/src/style/arena.rs', blocks: ['rust:size'] },
  { file: 'crates/mason-core/src/style/utils.rs', blocks: ['rust:codes'] },
  { file: `${NATIVE}/mason-android/masonkit/src/main/java/org/nativescript/mason/masonkit/Style.kt`, blocks: ['kotlin:offsets', 'kotlin:state'] },
  { file: `${NATIVE}/mason-ios/Mason/Mason/MasonStyle.swift`, blocks: ['swift:offsets', 'swift:state'] },
  { file: 'packages/mason-core/style.ts', blocks: ['ts:offsets', 'ts:state'] },
];

function cppHeader(s) {
  const field = lines(s.style, '//', (f) => `inline constexpr uint32_t ${cppName(f.name)} = ${f.offset};`);
  const state = lines(s.state, '//', (b) => (stateName(b, 'cpp') ? `inline constexpr uint32_t ${stateName(b, 'cpp')} = ${b.bit};` : null));
  const indent = (l) => (l ? `    ${l}` : l);
  return [
    `// Generated from ${SCHEMA_REL} by tools/scripts/style-keys/generate.mjs. Do not edit.`,
    '#pragma once',
    '#include <cstdint>',
    '',
    '// Byte offsets into the shared style buffer.',
    'namespace mason_style_keys',
    '{',
    indent(`inline constexpr uint32_t kStyleBufferSize = ${s.bufferSize};`),
    '',
    ...codeLines(s, (c) => `inline constexpr ${codeType(c, 'cpp')} ${cppName(c.name)} = ${c.value};`).map(indent),
    ...field.map(indent),
    '}',
    '',
    '// Bit numbers of the 128-bit style dirty mask.',
    'namespace mason_state_keys',
    '{',
    ...state.map(indent),
    '}',
    '',
  ].join('\n');
}

const FILES = [{ file: `${NATIVE}/windows/Mason/StyleKeys.h`, render: cppHeader }];

// Background and clip-path buffers: records and enum codes, generated as whole files per language.
function recordSchema(file, records, kotlin, swift, cpp) {
  const path = resolve(here, file);
  return { path, rel: relative(root, path).replaceAll('\\', '/'), records, kotlin, swift, cpp };
}

const BG = recordSchema('background-buffer.schema', ['header', 'layer', 'stop'], 'BackgroundBuffer', 'BackgroundBuffer', 'mason_background_buffer');
const CLIP = recordSchema('clip-path-buffer.schema', ['header', 'point'], 'ClipPathBuffer', 'ClipPathBuffer', 'mason_clip_path_buffer');
const FILTER = recordSchema('filter-buffer.schema', ['header', 'func'], 'FilterBuffer', 'FilterBuffer', 'mason_filter_buffer');
const SHADOW = recordSchema('shadow-buffer.schema', ['header', 'shadow'], 'ShadowBuffer', 'ShadowBuffer', 'mason_shadow_buffer');
const TRANSFORM = recordSchema('transform-buffer.schema', ['header', 'func'], 'TransformBuffer', 'TransformBuffer', 'mason_transform_buffer');
const STYLE_WRITE = recordSchema('style-write.schema', [], 'StyleWrite', 'StyleWrite', 'mason_style_write');
const SVG = recordSchema('svg-buffer.schema', ['header'], 'SvgBuffer', 'SvgBuffer', 'mason_svg_buffer');
const NINE = recordSchema('nine-slice-buffer.schema', ['header', 'value'], 'NineSliceBuffer', 'NineSliceBuffer', 'mason_nine_slice_buffer');

export function parseRecordSchema(text, def = BG) {
  const records = Object.fromEntries(def.records.map((r) => [r, { fields: [], size: 0 }]));
  const enums = [];
  let current = null;
  const fail = (line, msg) => {
    throw new Error(`${def.rel}:${line}: ${msg}`);
  };
  text.split('\n').forEach((raw, i) => {
    const line = i + 1;
    const hash = raw.indexOf('#');
    const body = (hash >= 0 ? raw.slice(0, hash) : raw).trim();
    const comment = hash >= 0 ? raw.slice(hash + 1).trim() : '';
    const header = /^\[(\w+)(?:\s+(\w+))?\]$/.exec(body);
    if (header) {
      if (header[1] === 'enum') {
        current = { kind: 'enum', name: header[2], values: [], next: 0 };
        enums.push(current);
      } else if (records[header[1]]) {
        current = { kind: 'record', record: records[header[1]] };
      } else fail(line, `unknown section [${header[1]}]`);
      return;
    }
    if (!body || !current) return;
    const tokens = body.split(/\s+/);
    const name = tokens.shift();
    if (!/^[A-Z][A-Z0-9_]*$/.test(name)) fail(line, `bad name "${name}"`);
    if (current.kind === 'record') {
      const type = tokens.shift();
      const size = SIZES[type];
      if (!size) fail(line, `${name}: unknown type "${type}"`);
      const rec = current.record;
      if (rec.fields.some((f) => f.name === name)) fail(line, `${name} is already defined`);
      if (rec.size % size !== 0) fail(line, `${name}: ${type} at byte ${rec.size} is not aligned`);
      rec.fields.push({ name, type, offset: rec.size, comment });
      rec.size += size;
    } else {
      const pin = tokens.length ? /^@(\d+)$/.exec(tokens[0]) : null;
      if (tokens.length && !pin) fail(line, `${name}: unexpected "${tokens[0]}"`);
      const value = pin ? Number(pin[1]) : current.next;
      if (current.values.some((v) => v.name === name)) fail(line, `${name} is already defined`);
      current.values.push({ name, value, comment });
      current.next = value + 1;
    }
  });
  for (const r of def.records) records[r].stride = Math.ceil(records[r].size / 4) * 4;
  return { def, records, enums };
}

const pascal = (name) => camel(name).replace(/^./, (c) => c.toUpperCase());
const note = (c) => (c ? ` // ${c}` : '');
const banner = (s) => `// Generated from ${s.def.rel} by tools/scripts/style-keys/generate.mjs. Do not edit.`;

function recRust(s) {
  const out = [banner(s), '#![allow(dead_code)]', ''];
  for (const r of s.def.records) {
    const rec = s.records[r];
    out.push(`pub mod ${r} {`, `    pub const STRIDE: usize = ${rec.stride};`);
    for (const f of rec.fields) out.push(`    pub const ${f.name}: usize = ${f.offset};${note(f.comment)}`);
    out.push('}', '');
  }
  for (const e of s.enums) {
    out.push(`pub mod ${e.name.toLowerCase()} {`);
    for (const v of e.values) out.push(`    pub const ${v.name}: u8 = ${v.value};${note(v.comment)}`);
    out.push('}', '');
  }
  return out.join('\n');
}

function recKotlin(s) {
  const out = [banner(s), 'package org.nativescript.mason.masonkit', '', `object ${s.def.kotlin} {`];
  for (const r of s.def.records) {
    const rec = s.records[r];
    out.push(`  object ${pascal(r)} {`, `    const val STRIDE = ${rec.stride}`);
    for (const f of rec.fields) out.push(`    const val ${f.name} = ${f.offset}${note(f.comment)}`);
    out.push('  }', '');
  }
  for (const e of s.enums) {
    out.push(`  object ${pascal(e.name)} {`);
    for (const v of e.values) out.push(`    const val ${v.name} = ${v.value}${note(v.comment)}`);
    out.push('  }', '');
  }
  if (out[out.length - 1] === '') out.pop();
  out.push('}', '');
  return out.join('\n');
}

function recSwift(s) {
  const out = [banner(s), '', `public enum ${s.def.swift} {`];
  for (const r of s.def.records) {
    const rec = s.records[r];
    out.push(`  public enum ${pascal(r)} {`, `    public static let STRIDE = ${rec.stride}`);
    for (const f of rec.fields) out.push(`    public static let ${f.name} = ${f.offset}${note(f.comment)}`);
    out.push('  }', '');
  }
  for (const e of s.enums) {
    out.push(`  public enum ${pascal(e.name)} {`);
    for (const v of e.values) out.push(`    public static let ${v.name}: UInt8 = ${v.value}${note(v.comment)}`);
    out.push('  }', '');
  }
  if (out[out.length - 1] === '') out.pop();
  out.push('}', '');
  return out.join('\n');
}

function recCpp(s) {
  const out = [banner(s), '#pragma once', '#include <cstdint>', '', `namespace ${s.def.cpp}`, '{'];
  for (const r of s.def.records) {
    const rec = s.records[r];
    out.push(`    namespace ${r}`, '    {', `        inline constexpr uint32_t kStride = ${rec.stride};`);
    for (const f of rec.fields) out.push(`        inline constexpr uint32_t ${cppName(f.name)} = ${f.offset};${note(f.comment)}`);
    out.push('    }', '');
  }
  for (const e of s.enums) {
    out.push(`    namespace ${e.name.toLowerCase()}`, '    {');
    for (const v of e.values) out.push(`        inline constexpr uint8_t ${cppName(v.name)} = ${v.value};${note(v.comment)}`);
    out.push('    }', '');
  }
  if (out[out.length - 1] === '') out.pop();
  out.push('}', '');
  return out.join('\n');
}

const bgTs = (s) => propertyTs(s, 'Background', 'BackgroundProperty');
const styleWriteTs = (s) => propertyTs(s, 'Style write', 'StyleWriteProperty');

function propertyTs(s, what, name) {
  // TS only names properties.
  const prop = s.enums.find((e) => e.name === 'PROPERTY');
  const out = [banner(s), '', `/** ${what} property codes for the native setters. */`, `export const ${name} = {`];
  for (const v of prop.values) out.push(`  ${pascal(v.name)}: ${v.value},`);
  out.push('} as const;', `export type ${name} = (typeof ${name})[keyof typeof ${name}];`, '');
  return out.join('\n');
}

const KOTLIN_DIR = `${NATIVE}/mason-android/masonkit/src/main/java/org/nativescript/mason/masonkit`;
const RECORD_FILES = [
  [BG, 'crates/mason-core/src/css/buffer_keys.rs', recRust],
  [BG, `${KOTLIN_DIR}/BackgroundBuffer.kt`, recKotlin],
  [BG, `${NATIVE}/mason-ios/Mason/Mason/BackgroundBuffer.swift`, recSwift],
  [BG, `${NATIVE}/windows/Mason/BackgroundBuffer.h`, recCpp],
  [BG, 'packages/mason-core/background-property.ts', bgTs],
  [CLIP, 'crates/mason-core/src/css/clip_keys.rs', recRust],
  [CLIP, `${KOTLIN_DIR}/ClipPathBuffer.kt`, recKotlin],
  [CLIP, `${NATIVE}/mason-ios/Mason/Mason/ClipPathBuffer.swift`, recSwift],
  [CLIP, `${NATIVE}/windows/Mason/ClipPathBuffer.h`, recCpp],
  [NINE, 'crates/mason-core/src/css/nine_slice_keys.rs', recRust],
  [FILTER, 'crates/mason-core/src/css/filter_keys.rs', recRust],
  [SHADOW, 'crates/mason-core/src/css/shadow_keys.rs', recRust],
  [TRANSFORM, 'crates/mason-core/src/css/transform_keys.rs', recRust],
  [TRANSFORM, `${KOTLIN_DIR}/TransformBuffer.kt`, recKotlin],
  [SHADOW, `${KOTLIN_DIR}/ShadowBuffer.kt`, recKotlin],
  [SHADOW, `${NATIVE}/mason-ios/Mason/Mason/ShadowBuffer.swift`, recSwift],
  [SHADOW, `${NATIVE}/windows/Mason/ShadowBuffer.h`, recCpp],
  [FILTER, `${KOTLIN_DIR}/FilterBuffer.kt`, recKotlin],
  [FILTER, `${NATIVE}/mason-ios/Mason/Mason/FilterBuffer.swift`, recSwift],
  [SVG, 'crates/mason-core/src/css/svg_keys.rs', recRust],
  [SVG, `${KOTLIN_DIR}/SvgBuffer.kt`, recKotlin],
  [SVG, `${NATIVE}/mason-ios/Mason/Mason/SvgBuffer.swift`, recSwift],
  [SVG, `${NATIVE}/windows/Mason/SvgBuffer.h`, recCpp],
  [STYLE_WRITE, 'crates/mason-core/src/css/style_write_keys.rs', recRust],
  [STYLE_WRITE, `${KOTLIN_DIR}/StyleWrite.kt`, recKotlin],
  [STYLE_WRITE, `${NATIVE}/mason-ios/Mason/Mason/StyleWrite.swift`, recSwift],
  [STYLE_WRITE, `${NATIVE}/windows/Mason/StyleWrite.h`, recCpp],
  [STYLE_WRITE, 'packages/mason-core/style-write-property.ts', styleWriteTs],
  [NINE, `${KOTLIN_DIR}/NineSliceBuffer.kt`, recKotlin],
  [NINE, `${NATIVE}/mason-ios/Mason/Mason/NineSliceBuffer.swift`, recSwift],
  [NINE, `${NATIVE}/windows/Mason/NineSliceBuffer.h`, recCpp],
];

function fillRegions(source, file, blocks, schema) {
  let out = source;
  for (const block of blocks) {
    const name = block.split(':')[1];
    const lineList = out.split('\n');
    const begin = lineList.findIndex((l) => l.includes(`<style-keys:${name}>`));
    const end = lineList.findIndex((l) => l.includes(`</style-keys:${name}>`));
    if (begin < 0 || end < begin) throw new Error(`${file}: missing <style-keys:${name}> ... </style-keys:${name}> markers`);
    const indent = /^\s*/.exec(lineList[begin])[0];
    const body = RENDER[block](schema).map((l) => (l ? indent + l : l));
    lineList.splice(begin + 1, end - begin - 1, ...body);
    out = lineList.join('\n');
  }
  return out;
}

function main() {
  const check = process.argv.includes('--check');
  const read = (path) => readFileSync(path, 'utf8').replaceAll('\r\n', '\n');
  const schema = parseSchema(read(SCHEMA));
  const outputs = [];
  for (const { file, blocks } of REGIONS) {
    const path = resolve(root, file);
    const before = read(path);
    outputs.push({ file, path, before, after: fillRegions(before, file, blocks, schema) });
  }
  for (const { file, render } of FILES) {
    const path = resolve(root, file);
    const before = existsSync(path) ? read(path) : '';
    outputs.push({ file, path, before, after: render(schema) });
  }
  const parsed = new Map([BG, CLIP, NINE, FILTER, SHADOW, TRANSFORM, STYLE_WRITE, SVG].map((def) => [def, parseRecordSchema(read(def.path), def)]));
  for (const [def, file, render] of RECORD_FILES) {
    const path = resolve(root, file);
    const before = existsSync(path) ? read(path) : '';
    outputs.push({ file, path, before, after: render(parsed.get(def)) });
  }

  const stale = outputs.filter((o) => o.before !== o.after);
  const fields = schema.style.filter((e) => e.kind === 'field').length;
  const bits = schema.state.filter((e) => e.kind === 'bit').length;
  if (check) {
    if (stale.length) {
      console.error(`StyleKeys are stale in:\n${stale.map((o) => `  ${o.file}`).join('\n')}\nRun \`npm run gen:style-keys\` and commit the result.`);
      process.exit(1);
    }
    console.log(`StyleKeys up to date: ${fields} fields, ${bits} state bits, buffer ${schema.bufferSize} bytes.`);
    return;
  }
  for (const o of stale) writeFileSync(o.path, o.after);
  console.log(`${fields} fields, ${bits} state bits, buffer ${schema.bufferSize} bytes. Updated ${stale.length} file(s)${stale.length ? `:\n${stale.map((o) => `  ${o.file}`).join('\n')}` : '.'}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
