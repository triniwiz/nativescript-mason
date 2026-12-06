import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, relative, resolve } from 'node:path';
import { androidProfile } from './android-profile.mjs';
import { generateAndroidTypes } from './android-native-types.mjs';
import { generateIosTypes } from './ios-native-types.mjs';
import { androidProfileElementsSource, androidRichCommonSource, desktopHtmlSource, layoutCommonSource,
  layoutTypes, linuxFacadeSource, profileTreeSource, windowsBridgeTypes } from './runtime-sources.mjs';
import { fullSourceRoot, workspaceRoot } from './sources.mjs';
import { windowsPackageTargets } from './windows-sources.mjs';

const { features, name, stage: androidStage, native, output: androidOutput } = androidProfile();
const desktop = process.argv.includes('--universal');
const mobile = desktop || process.argv.includes('--mobile');
const stage = desktop ? androidStage + '-universal' : mobile ? androidStage + '-mobile' : androidStage;
const output = desktop ? resolve(workspaceRoot, 'dist/packages/masonkit-universal-profiles', name) :
  mobile ? resolve(workspaceRoot, 'dist/packages/masonkit-mobile-profiles', name) : androidOutput;
const iosNative = resolve(workspaceRoot, 'dist/native/masonkit-ios-profiles', name);
const iosFramework = resolve(iosNative, 'Mason.xcframework');
const sourceRoot = resolve(stage, 'runtime');
const compiled = resolve(stage, 'compiled');
const enabled = new Set(features);
const options = {
  images: enabled.has('images'), inputs: enabled.has('inputs'), rich: enabled.has('rich-text'),
  buttons: enabled.has('buttons'), lists: enabled.has('lists'), mobile, desktop,
};
const web = enabled.has('web-elements');
const desktopHtml = desktop && enabled.has('html');
const leafFiles = ['index.android.ts', 'index.d.ts', ...(mobile ? ['index.ios.ts'] : []),
  ...(desktop ? ['index.linux.ts', 'index.windows.ts'] : [])];

function write(name, text) {
  const dest = resolve(sourceRoot, name);
  mkdirSync(dirname(dest), { recursive: true });
  writeFileSync(dest, text);
}
function copy(name) {
  write(name, readFileSync(resolve(fullSourceRoot, name)));
}
function files(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory() ? files(resolve(directory, entry.name)) : [resolve(directory, entry.name)]);
}
const readJson = (file) => JSON.parse(readFileSync(file, 'utf8'));
const sha256 = (data) => createHash('sha256').update(data).digest('hex');

const aar = resolve(native, 'masonkit-release.aar');
const manifest = readJson(resolve(native, 'manifest.json'));
assert.deepEqual(manifest.features, features, 'The Android AAR has a different feature selection.');
assert.equal(createHash('sha256').update(readFileSync(aar)).digest('hex'), manifest.aarSha256);
for (const dir of [sourceRoot, compiled]) rmSync(dir, { recursive: true, force: true });

const projected = new Set([
  'common.ts', 'web.ts', 'elements.ts', 'framework-registry.ts', 'text-runs.ts', 'html.ts', 'inner-html-builder.ts',
  'index.android.ts', 'index.d.ts', 'references.d.ts',
]);
for (const name of readdirSync(fullSourceRoot)) {
  if (/\.ts$/.test(name) && !/\.(ios|linux|windows|spec|test)\./.test(name) && !projected.has(name)) copy(name);
}
for (const directory of ['view', 'scroll', 'utils']) {
  for (const name of leafFiles) copy(`${directory}/${name}`);
}
write('common.ts', options.rich ? androidRichCommonSource(features) : layoutCommonSource(options));
if (!options.rich) {
  // Shared property declarations need a container style receiver in layout profiles.
  write('properties.ts', readFileSync(resolve(fullSourceRoot, 'properties.ts'), 'utf8')
    .replaceAll('TextBase, ViewBase', 'ViewBase').replaceAll('WeakRef<TextBase>', 'WeakRef<ViewBase>'));
}
for (const name of [
  ...(options.rich ? ['framework-registry.ts', 'text-runs.ts'] : []),
  ...(web ? ['web.ts'] : []),
  ...(desktop ? ['mask.windows.ts', 'panel-helpers.windows.ts'] : []),
  ...(desktopHtml ? ['html.ts'] : []),
]) copy(name);
if (desktop) write('native.linux.ts', linuxFacadeSource(features));
if (desktopHtml) write('inner-html-builder.ts', desktopHtmlSource(options));

const widgets = [
  ...(options.rich ? [
    { name: 'Text', directory: 'text' },
    { name: 'Br', directory: 'br' },
    { name: 'TextNode', directory: 'text-node', register: false },
  ] : []),
  ...(options.inputs ? [{ name: 'Input', directory: 'input', common: true }, { name: 'TextArea', directory: 'textarea', common: true }] : []),
  ...(options.images ? [{ name: 'Img', directory: 'img' }] : []),
  ...(options.buttons ? [{ name: 'Button', directory: 'button' }] : []),
  ...(options.lists ? [{ name: 'OrderedList, UnorderedList', directory: 'list', common: true }, { name: 'Li', directory: 'li', root: false }] : []),
];
for (const { directory, common } of widgets) {
  for (const name of [...leafFiles, ...(common ? ['common.ts'] : [])]) copy(`${directory}/${name}`);
}
if (mobile && options.lists) {
  const file = 'li/index.ios.ts';
  // Mason adds this selector through the UIView category in Mason-Swift.h.
  // It is absent when the metadata generator skips UIKit categories.
  write(file, readFileSync(resolve(fullSourceRoot, file), 'utf8').replace(
    'const nativeView = this._view;',
    'const nativeView = this._view as MasonLi & { mason_addChildAtElement(element: MasonElementObjc, index: number): void };',
  ));
}
const exports = widgets.filter(({ root }) => root !== false)
  .map(({ name, directory }) => `export { ${name} } from './${directory}';\n`).join('');
const baseline = `
export { View } from './view';
export { Scroll } from './scroll';
export { ViewBase, Event, PointerEvent } from './common';
export { setAppFolder } from './app-folder';
export { setCssDiagnostics, getCssDiagnostics, clearCssDiagnostics, formatCssDiagnostics, cssDiagnosticsEnabled } from './diagnostics';
export { setCssUnitContext, cssUnits } from './units';
export { registerAppFontsDirectory } from './fonts';
`;
const textExports = options.rich ? `
export { frameworkRegistry, readChildNodes, readLinkedList, type MasonFrameworkAdapter, type MasonNodeKind } from './framework-registry';
export { hasTextRun } from './text-runs';
` : '';
const fullAndroidEntry = readFileSync(resolve(fullSourceRoot, 'index.android.ts'), 'utf8');
const shadowOptions = fullAndroidEntry.slice(fullAndroidEntry.indexOf('export type BoxShadowRenderMode'));
const entry = baseline + exports + textExports + (web ? "export * from './web';\n" : '');
write('index.android.ts', "import { registerAppFontsDirectory } from './fonts';\n" + entry + shadowOptions);
if (mobile) {
  const iosManifest = readJson(resolve(iosNative, 'manifest.json'));
  assert.deepEqual(iosManifest.features, features, 'The Apple framework has a different feature selection.');
  const fullIosEntry = readFileSync(resolve(fullSourceRoot, 'index.ios.ts'), 'utf8');
  write('index.ios.ts', entry + fullIosEntry.slice(fullIosEntry.indexOf('export type BoxShadowRenderMode')));
  write('tree/index.ios.ts', profileTreeSource('ios', options));
}
if (desktop) {
  for (const platform of ['linux', 'windows']) {
    const fullEntry = readFileSync(resolve(fullSourceRoot, `index.${platform}.ts`), 'utf8');
    const imports = (platform === 'linux' ? "import './native.linux';\n" : '') +
      (desktopHtml ? "import './inner-html-builder';\n" : '');
    write(`index.${platform}.ts`, imports + entry + fullEntry.slice(fullEntry.indexOf('export type BoxShadowRenderMode')));
    write(`tree/index.${platform}.ts`, profileTreeSource(platform, options));
  }
}
write('index.d.ts', (desktop ? '/// <reference path="./typings/windows.d.ts" />\n/// <reference path="./typings/linux.d.ts" />\n' : '') +
  (mobile ? '/// <reference path="./typings/objc!Mason.d.ts" />\n' : '') + '/// <reference path="./typings/android.d.ts" />\nexport type * from "./layout-types";\n' + entry + `
export declare function setBoxShadowRenderMode(mode: 'auto' | 'render-node' | 'software'): void;
export declare function setBoxShadowSoftwareRasterScale(scale: number | null): void;
`);
write('layout-types.d.ts', layoutTypes(options));
write('tree/index.android.ts', profileTreeSource('android', options));
write('tree/index.d.ts', profileTreeSource('types', options));
write('elements.ts', androidProfileElementsSource(widgets.filter(({ register }) => register !== false), web));

// Shared TS still has platform branches for the full build. The mobile package
// replaces the Apple ambient declarations with metadata from the selected framework.
for (const name of ['objc!Mason.d.ts', 'objc!ObjectiveC.d.ts', 'windows.d.ts', 'linux.d.ts']) copy(`typings/${name}`);
await generateAndroidTypes(aar, resolve(sourceRoot, 'typings'), resolve(stage, 'typegen'));
if (mobile) {
  const simulator = readdirSync(iosFramework).find((item) => /^ios-.*-simulator$/.test(item));
  assert.ok(simulator, 'Apple framework has no iOS Simulator slice.');
  const generated = resolve(stage, 'ios-types');
  mkdirSync(generated, { recursive: true });
  generateIosTypes(resolve(iosFramework, simulator), generated);
  copyFileSync(resolve(generated, 'objc!Mason.d.ts'), resolve(sourceRoot, 'typings/objc!Mason.d.ts'));
}
const modules = relative(sourceRoot, resolve(workspaceRoot, 'node_modules')).replaceAll('\\', '/');
write('references.d.ts', [
  ...['@nativescript/core/global-types.d.ts', '@nativescript/types-ios/index.d.ts', '@nativescript/types-android/index.d.ts']
    .map((name) => `/// <reference path="${modules}/${name}" />`),
  'declare const __WINDOWS__: boolean;',
  'declare const __LINUX__: boolean;',
].join('\n') + '\n');
write('tsconfig.json', JSON.stringify({
  extends: resolve(workspaceRoot, 'tsconfig.base.json'),
  compilerOptions: { rootDir: '.', outDir: compiled, sourceMap: false },
  include: ['**/*.ts'], exclude: [],
}, null, 2));
const require = createRequire(import.meta.url);
execFileSync(process.execPath, [require.resolve('typescript/bin/tsc'), '-p', resolve(sourceRoot, 'tsconfig.json'), '--pretty', 'false'], { stdio: 'inherit' });

const desktopFiles = [];
if (desktop) {
  const linux = resolve(workspaceRoot, 'dist/native/masonkit-linux-profiles', name);
  const windows = resolve(workspaceRoot, 'dist/native/masonkit-windows-profiles', name);
  const header = resolve(linux, 'include/mason_linux.h');
  for (const arch of ['x64', 'arm64']) {
    const linuxPath = resolve(linux, 'lib', arch);
    const windowsPath = resolve(windows, arch);
    const gtk = readJson(resolve(linuxPath, 'manifest.json'));
    const winrt = readJson(resolve(windowsPath, 'manifest.json'));
    for (const artifact of [gtk, winrt]) {
      assert.deepEqual(artifact.features, features, `The desktop ${arch} artifact has a different feature selection.`);
      assert.equal(artifact.arch, arch);
    }
    assert.equal(sha256(readFileSync(header)), gtk.headerSha256, 'GTK header');
    for (const [dir, destination, artifactHashes] of [
      [linuxPath, `platforms/linux/lib/${arch}`, { 'libmasonkit.so': gtk.sha256 }],
      [windowsPath, `platforms/windows/${arch}`, {
        'NativeScript.Mason.dll': winrt.hashes['NativeScript.Mason.dll'],
        'NativeScript.Mason.winmd': winrt.hashes['NativeScript.Mason.winmd'],
      }],
    ]) {
      for (const [file, hash] of Object.entries(artifactHashes)) {
        assert.equal(sha256(readFileSync(resolve(dir, file))), hash, file);
        desktopFiles.push([resolve(dir, file), `${destination}/${file}`]);
      }
      desktopFiles.push([resolve(dir, 'manifest.json'), `${destination}/manifest.json`]);
    }
  }
  const symbols = new Set([...readFileSync(header, 'utf8').matchAll(/\b(mason_gtk_\w+)\(/g)].map((entry) => entry[1]));
  const facade = readFileSync(resolve(compiled, 'native.linux.js'), 'utf8');
  for (const [, symbol] of facade.matchAll(/\b(mason_gtk_\w+)\(/g)) assert.ok(symbols.has(symbol), `Unsupplied GTK symbol: ${symbol}`);
  write('typings/windows.d.ts', windowsBridgeTypes({ ...options, web }));
  write('typings/linux.d.ts', readFileSync(resolve(sourceRoot, 'typings/linux.d.ts'), 'utf8').split('\n').filter((line) => {
    const symbol = line.match(/^declare function (mason_gtk_\w+)\(/)?.[1];
    return !symbol || symbols.has(symbol);
  }).join('\n'));
  desktopFiles.push([header, 'platforms/linux/include/mason_linux.h']);
}

rmSync(output, { recursive: true, force: true });
for (const filename of files(compiled)) {
  const name = relative(compiled, filename);
  const dest = resolve(output, name);
  mkdirSync(dirname(dest), { recursive: true });
  if (name.endsWith('.js')) {
    const source = readFileSync(filename, 'utf8');
    writeFileSync(dest, desktop ? source :
      source.replace(mobile ? /\b__(WINDOWS|LINUX)__\b/g : /\b__(WINDOWS|LINUX|APPLE)__\b/g, 'false'));
  } else {
    copyFileSync(filename, dest);
  }
}
for (const name of [
  'index.d.ts', 'layout-types.d.ts', 'view/index.d.ts', 'scroll/index.d.ts', 'tree/index.d.ts',
  'typings/android.d.ts', 'typings/android-declarations.d.ts',
  ...(mobile ? ['typings/objc!Mason.d.ts', 'typings/objc!ObjectiveC.d.ts'] : []),
  ...(desktop ? ['typings/windows.d.ts', 'typings/linux.d.ts'] : []),
  ...widgets.map(({ directory }) => `${directory}/index.d.ts`),
]) {
  const dest = resolve(output, name);
  mkdirSync(dirname(dest), { recursive: true });
  copyFileSync(resolve(sourceRoot, name), dest);
}
const android = resolve(output, 'platforms/android');
mkdirSync(android, { recursive: true });
for (const file of ['masonkit-release.aar', 'include.gradle', 'manifest.json']) {
  copyFileSync(resolve(native, file), resolve(android, file));
}
if (mobile) {
  const ios = resolve(output, 'platforms/ios');
  mkdirSync(ios, { recursive: true });
  cpSync(iosFramework, resolve(ios, 'Mason.xcframework'), { recursive: true });
  copyFileSync(resolve(iosNative, 'manifest.json'), resolve(ios, 'manifest.json'));
}
if (desktop) {
  for (const [source, file] of desktopFiles) {
    const dest = resolve(output, file);
    mkdirSync(dirname(dest), { recursive: true });
    copyFileSync(source, dest);
  }
  writeFileSync(resolve(output, 'platforms/windows/plugin.targets'), windowsPackageTargets(features));
}
const pkg = readJson(resolve(fullSourceRoot, 'package.json'));
writeFileSync(resolve(output, 'package.json'), JSON.stringify({
  name: pkg.name, version: pkg.version, description: pkg.description, license: pkg.license,
  main: pkg.main, types: './index.d.ts', dependencies: pkg.dependencies,
  nativescript: { platforms: { android: '9.1.1', ...(mobile ? { ios: '9.1.0' } : {}),
    ...(desktop ? { windows: pkg.nativescript.platforms.windows, linux: pkg.nativescript.platforms.linux } : {}) } },
  masonkit: { features, androidAbis: manifest.abis },
}, null, 2) + '\n');
for (const name of ['nativescript.webpack.js', 'postcss-guard.js', 'README.md']) {
  copyFileSync(resolve(fullSourceRoot, name), resolve(output, name));
}
copyFileSync(resolve(workspaceRoot, 'LICENSE'), resolve(output, 'LICENSE'));
console.log(`Assembled ${pkg.name} with ${features.join(', ') || 'layout'} in ${output}.`);
