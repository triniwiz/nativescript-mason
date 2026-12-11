import { execFileSync } from 'node:child_process';
import { closeSync, existsSync, mkdirSync, openSync, readFileSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { workspaceRoot } from './sources.mjs';

export function generateIosTypes(frameworks, output) {
  const version = '9.1.0';
  const stage = resolve(workspaceRoot, 'tmp/masonkit-ios-profiles/sdk', version);
  const distribution = 'framework/internal/metadata-generator-' + (process.arch === 'arm64' ? 'arm64' : 'x86_64');
  const generator = distribution + '/bin/objc-metadata-generator';
  const filename = resolve(stage, 'package', generator);
  if (!existsSync(filename)) {
    mkdirSync(stage, { recursive: true });
    const [packed] = JSON.parse(execFileSync('npm', ['pack', '--ignore-scripts', '--json', `@nativescript/ios@${version}`], {
      cwd: stage, encoding: 'utf8',
    }));
    execFileSync('tar', ['-xzf', packed.filename, 'package/' + distribution], { cwd: stage });
  }
  const sdk = (flag) => execFileSync('xcrun', ['--sdk', 'iphonesimulator', flag], { encoding: 'utf8' }).trim();
  rmSync(resolve(output, 'objc!Mason.d.ts'), { force: true });
  const log = resolve(output, 'generator.log');
  const fd = openSync(log, 'w');
  try {
    execFileSync(filename, [
      '-output-typescript', output, 'Xclang', '-isysroot', sdk('--show-sdk-path'), '-std=gnu17',
      '-target', `arm64-apple-ios${sdk('--show-sdk-version')}-simulator`, `-F${frameworks}`,
    ], { cwd: resolve(filename, '..'), stdio: ['ignore', fd, fd] });
  } finally {
    closeSync(fd);
  }
  if (!existsSync(resolve(output, 'objc!Mason.d.ts'))) throw new Error(`NativeScript did not generate Mason declarations. See ${log}.`);
  if (/\berror:/.test(readFileSync(log, 'utf8'))) console.warn(`The NativeScript iOS generator reported diagnostics. See ${log}.`);
}
