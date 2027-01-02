import { describe, expect, it } from 'vitest';
import { readdirSync, readFileSync } from 'node:fs';
import { extname, join, relative } from 'node:path';
import vm from 'node:vm';
import { build } from 'esbuild';

const CORE_ROOT = __dirname;
const CODE_EXTENSIONS = new Set(['.ts', '.js', '.mjs', '.cjs']);

function walkFiles(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name === 'node_modules' || entry.name === 'dist') continue;
      out.push(...walkFiles(full));
    } else if (CODE_EXTENSIONS.has(extname(entry.name))) {
      out.push(full);
    }
  }
  return out;
}

describe('@triniwiz/mason-core zero-legacy-core boundary', () => {
  it('has zero imports or requires of @nativescript/core in every .ts/.js file', () => {
    const files = walkFiles(CORE_ROOT).filter((file) => !file.endsWith('.spec.ts'));
    expect(files.length).toBeGreaterThan(20);

    const violations: string[] = [];
    const forbidden = /(?:from\s+['"]@nativescript\/core(?:\/|['"])|require\(\s*['"]@nativescript\/core(?:\/|['"])|import\(\s*['"]@nativescript\/core(?:\/|['"]))/;

    for (const file of files) {
      const content = readFileSync(file, 'utf8');
      const lines = content.split(/\r?\n/);
      lines.forEach((line, idx) => {
        if (forbidden.test(line)) {
          violations.push(`${relative(CORE_ROOT, file)}:${idx + 1}: ${line.trim()}`);
        }
      });
    }

    expect(violations).toEqual([]);
  });

  it('declares zero @nativescript/core dependency in package.json', () => {
    const pkg = JSON.parse(readFileSync(join(CORE_ROOT, 'package.json'), 'utf8'));
    expect(pkg.name).toBe('@triniwiz/mason-core');
    expect(pkg.dependencies?.['@nativescript/core']).toBeUndefined();
    expect(pkg.peerDependencies?.['@nativescript/core']).toBeUndefined();
  });

  it('has zero unguarded __*__ bundler globals and zero export const enum declarations', () => {
    const files = walkFiles(CORE_ROOT).filter((file) => !file.endsWith('.spec.ts') && !file.endsWith('ambient.d.ts') && !file.endsWith('platform.ts'));
    const globalViolations: string[] = [];
    const constEnumViolations: string[] = [];
    const globalRe = /\b__(?:ANDROID|APPLE|IOS|VISIONOS|WINDOWS|LINUX|HARMONYOS|DEV)__\b/;
    const constEnumRe = /\bexport\s+const\s+enum\b/;

    for (const file of files) {
      const content = readFileSync(file, 'utf8');
      const lines = content.split(/\r?\n/);
      lines.forEach((line, idx) => {
        if (globalRe.test(line)) {
          globalViolations.push(`${relative(CORE_ROOT, file)}:${idx + 1}: ${line.trim()}`);
        }
        if (constEnumRe.test(line)) {
          constEnumViolations.push(`${relative(CORE_ROOT, file)}:${idx + 1}: ${line.trim()}`);
        }
      });
    }

    expect(globalViolations).toEqual([]);
    expect(constEnumViolations).toEqual([]);
  });

  it('imports cleanly in a bare JS environment with zero __*__ globals defined', async () => {
    const result = await build({
      entryPoints: [join(CORE_ROOT, 'index.ts')],
      bundle: true,
      write: false,
      format: 'cjs',
      platform: 'node',
      target: 'es2020',
    });
    expect(result.outputFiles).toHaveLength(1);
    const code = result.outputFiles[0].text;

    const mod: { exports: Record<string, any> } = { exports: {} };
    const sandbox = {
      module: mod,
      exports: mod.exports,
      TextEncoder,
      TextDecoder,
      console,
      setTimeout,
      clearTimeout,
      queueMicrotask,
      performance,
    };
    vm.runInNewContext(code, sandbox, { filename: 'mason-core-bare-bundle.cjs' });

    expect(typeof mod.exports.Style).toBe('function');
    expect(typeof mod.exports.MasonBatchEncoder).toBe('function');
    expect(mod.exports.MasonBatchOpcode.OP_SET_ARIA).toBe(0x0f);
    expect(mod.exports.MasonBatchAriaProp.ValueText).toBe(12);
    expect(mod.exports.pureParseColor('#FF000080')?.hex).toBe('#FF000080');
    expect(mod.exports.parseLength('10dppx')).toEqual({ unit: 'dppx', value: 10 });
  });
});
