import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { dirname, resolve, sep } from 'node:path';
import { readMasonFeatureSelection } from './feature-selection.mjs';
import { workspaceRoot } from './sources.mjs';
import { stageWindowsSources } from './windows-sources.mjs';

const features = readMasonFeatureSelection(process.env.MASONKIT_FEATURES);
const stageOnly = process.argv.includes('--stage-only');
if (!stageOnly && process.platform !== 'win32') throw new Error('WinRT profiles require Windows and Visual Studio C++/WinRT build tools.');
const { profile, component } = stageWindowsSources(features);
if (stageOnly) {
  console.log('Staged WinRT sources in ' + component);
  process.exit(0);
}

const vswhere = resolve(process.env['ProgramFiles(x86)'], 'Microsoft Visual Studio/Installer/vswhere.exe');
const msbuild = execFileSync(vswhere, ['-latest', '-products', '*', '-requires', 'Microsoft.Component.MSBuild',
  '-find', 'MSBuild\\**\\Bin\\MSBuild.exe'], { encoding: 'utf8' }).trim().split(/\r?\n/)[0];
assert.ok(msbuild, 'MSBuild was not found.');
const archs = [
  { arch: 'x64', platform: 'x64', target: 'x86_64-pc-windows-msvc', machine: 0x8664 },
  ...(!process.argv.includes('--x64') ? [{ arch: 'arm64', platform: 'ARM64', target: 'aarch64-pc-windows-msvc', machine: 0xaa64 }] : []),
];

const native = resolve(workspaceRoot, 'dist/native/masonkit-windows-profiles', profile);
const build = (file, args, env = process.env) => execFileSync(file, args, { env, cwd: workspaceRoot, stdio: 'inherit' });
for (const { arch, platform, target, machine } of archs) {
  const flag = 'CARGO_TARGET_' + target.toUpperCase().replaceAll('-', '_') + '_RUSTFLAGS';
  const env = { ...process.env, [flag]: '-C target-feature=+crt-static', MBX_TARGET_VIEWS: '0' };
  const cargo = execFileSync('where.exe', ['cargo.exe'], { encoding: 'utf8' }).trim().split(/\r?\n/)[0];
  build(cargo, ['build', '-p', 'mason-windows', '--release', '--target', target], env);
  const product = resolve(dirname(component), 'products', arch) + sep;
  build(msbuild, [resolve(component, 'NativeScript.Mason.vcxproj'), '/restore', '/m', '/verbosity:minimal',
    '/p:Configuration=Release', '/p:Platform=' + platform, '/p:MasonRepoRoot=' + workspaceRoot + sep, '/p:OutDir=' + product]);
  const dll = 'NativeScript.Mason.dll';
  const winmd = 'NativeScript.Mason.winmd';
  const dest = resolve(native, arch);
  const bytes = readFileSync(resolve(product, dll));
  const offset = bytes.readUInt32LE(0x3c);
  assert.equal(bytes.toString('ascii', offset, offset + 4), 'PE\0\0');
  assert.equal(bytes.readUInt16LE(offset + 4), machine);
  build('pwsh.exe', ['-NoProfile', '-File', resolve(workspaceRoot, 'tools/masonkit-profiles/verify-winmd.ps1'),
    resolve(product, winmd), features.join(',')]);
  mkdirSync(dest, { recursive: true });
  const hashes = {};
  for (const name of [dll, winmd]) {
    const file = resolve(product, name);
    copyFileSync(file, resolve(dest, name));
    hashes[name] = createHash('sha256').update(readFileSync(file)).digest('hex');
  }
  writeFileSync(resolve(dest, 'manifest.json'), JSON.stringify({ features, arch, hashes }, null, 2) + '\n');
}
