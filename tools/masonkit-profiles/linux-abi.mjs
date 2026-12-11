import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { readMasonFeatureSelection } from './feature-selection.mjs';
import { workspaceRoot } from './sources.mjs';

const features = readMasonFeatureSelection(process.env.MASONKIT_FEATURES);
const [command, dest, arch] = process.argv.slice(2);
if (command === 'features') {
  console.log(features.join(','));
} else if (command === 'cargo-features') {
  console.log(features.filter((name) => name !== 'html').join(','));
} else if (command === 'verify') {
  const source = readFileSync(resolve(workspaceRoot, 'crates/mason-linux/src/ffi.rs'), 'utf8');
  const header = readFileSync(resolve(workspaceRoot, 'crates/mason-linux/include/mason_linux.h'), 'utf8');
  const library = resolve(dest, 'lib', arch, 'libmasonkit.so');
  const exported = new Set(execFileSync('nm', ['-D', '--defined-only', library], { encoding: 'utf8' })
    .split('\n').map((line) => line.match(/\b(mason_gtk_\w+)$/)?.[1]).filter(Boolean));
  const expected = new Map();
  for (const match of source.matchAll(/^(?:#\[cfg\(([^\n]*)\)\]\n)?#\[no_mangle\]\n(?:#\[allow\([^\n]*\)\]\n)*pub (?:unsafe )?extern "C" fn (mason_gtk_\w+)/gm)) {
    const [, condition, symbol] = match;
    const required = [...(condition ?? '').matchAll(/feature = "([^"]+)"/g)].map((feature) => feature[1]);
    assert.ok(!condition || /^(?:feature = "[\w-]+"|any\(feature = "[\w-]+"(?:, feature = "[\w-]+")+\))$/.test(condition),
      `Unsupported ABI feature condition for ${symbol}: ${condition}`);
    expected.set(symbol, !condition || required.some((feature) => features.includes(feature)));
  }
  const declared = new Set();
  const projected = header.split('\n').filter((line) => {
    const symbol = line.match(/\b(mason_gtk_\w+)\(/)?.[1];
    if (!symbol) return true;
    assert.ok(expected.has(symbol), `Header declaration ${symbol} has no Rust definition.`);
    declared.add(symbol);
    return expected.get(symbol);
  });
  assert.deepEqual(exported, new Set([...expected].filter(([, enabled]) => enabled).map(([symbol]) => symbol)));
  assert.deepEqual(declared, new Set(expected.keys()));
  const declarations = projected.join('\n');
  writeFileSync(resolve(dest, 'include/mason_linux.h'), declarations);
  writeFileSync(resolve(dest, 'lib', arch, 'manifest.json'), JSON.stringify({
    features, arch, sha256: createHash('sha256').update(readFileSync(library)).digest('hex'),
    headerSha256: createHash('sha256').update(declarations).digest('hex'),
  }, null, 2) + '\n');
  console.log(`Verified ${arch} GTK ABI with ${exported.size} exports.`);
} else {
  throw new Error(`Unknown GTK ABI command: ${command}`);
}
