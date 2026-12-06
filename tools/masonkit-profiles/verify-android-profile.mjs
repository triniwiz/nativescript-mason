import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import ts from 'typescript';
import { androidProfile } from './android-profile.mjs';

const { features, output, stage } = androidProfile();
const enabled = new Set(features);
const scratch = mkdtempSync(resolve(stage, 'verify-'));
const javaNamespace = 'org/nativescript/mason/masonkit';
const capabilities = {
  inputs: { classes: ['Input', 'TextArea'], exports: ['Input', 'TextArea'], modules: ['input', 'textarea'] },
  'rich-text': { classes: ['TextView', 'TextNode', 'Br'], exports: ['Text', 'TextNode', 'Br'], modules: ['text', 'text-node', 'br'] },
  images: { classes: ['Img'], exports: ['Img'], modules: ['img'] },
  buttons: { classes: ['Button'], exports: ['Button'], modules: ['button'] },
  lists: { classes: ['ListView', 'Li'], exports: ['OrderedList', 'UnorderedList'], modules: ['list', 'li'] },
  'web-elements': { classes: ['Details'] },
  html: { classes: ['HTMLParser'] },
};
const readJson = (file) => JSON.parse(readFileSync(file, 'utf8'));
const sha256 = (content) => createHash('sha256').update(content).digest('hex');

function run(command, args, options = {}) {
  return execFileSync(command, args, { maxBuffer: 16 * 1024 * 1024, ...options });
}

try {
  const manifest = readJson(resolve(output, 'package.json'));
  assert.equal(manifest.name, '@triniwiz/nativescript-masonkit');
  assert.deepEqual(manifest.masonkit.features, features);
  assert.deepEqual(Object.keys(manifest.nativescript.platforms), ['android']);
  const archive = resolve(scratch, `triniwiz-nativescript-masonkit-${manifest.version}.tgz`);
  run('npm', ['pack', '--pack-destination', scratch], { cwd: output });
  const inventory = run('tar', ['-tzf', archive], { encoding: 'utf8' }).trim().split('\n');
  const getFile = (name) => run('tar', ['-xOzf', archive, `package/${name}`]);

  const aars = inventory.filter((file) => file.endsWith('.aar'));
  assert.deepEqual(aars, ['package/platforms/android/masonkit-release.aar']);
  const aar = resolve(scratch, 'masonkit.aar');
  const jar = resolve(scratch, 'classes.jar');
  const aarBytes = getFile('platforms/android/masonkit-release.aar');
  const nativeManifest = JSON.parse(getFile('platforms/android/manifest.json').toString());
  assert.deepEqual(nativeManifest.features, features);
  assert.equal(nativeManifest.aarSha256, sha256(aarBytes));
  writeFileSync(aar, aarBytes);
  const aarFiles = run('unzip', ['-Z1', aar], { encoding: 'utf8' }).trim().split('\n');
  assert.deepEqual(manifest.masonkit.androidAbis, nativeManifest.abis);
  const libraries = nativeManifest.abis.map((abi) => `jni/${abi}/libmasonnative.so`);
  assert.deepEqual(aarFiles.filter((file) => file.endsWith('.so')).sort(), [...libraries].sort());
  for (const library of libraries) {
    assert.equal(sha256(run('unzip', ['-p', aar, library])), nativeManifest.jni[library], library);
  }
  writeFileSync(jar, run('unzip', ['-p', aar, 'classes.jar']));
  const classes = run('unzip', ['-Z1', jar], { encoding: 'utf8' }).trim().split('\n');
  assert.equal(new Set(classes).size, classes.length, 'Duplicate Android classes in the AAR.');

  const source = getFile('typings/android.d.ts').toString();
  const dts = ts.createSourceFile('android.d.ts', source, ts.ScriptTarget.Latest, true);
  assert.deepEqual(dts.parseDiagnostics, [], 'Generated Android bridge declarations must parse.');
  const bridgeClasses = new Set();
  function visit(node, scope = []) {
    if (ts.isModuleDeclaration(node)) {
      if (node.body) visit(node.body, [...scope, node.name.text]);
      return;
    }
    if (ts.isClassDeclaration(node) && node.name) bridgeClasses.add([...scope, node.name.text].join('/'));
    ts.forEachChild(node, (child) => visit(child, scope));
  }
  visit(dts);
  const root = getFile('index.d.ts').toString();
  const js = getFile('index.android.js').toString();
  for (const name of ['Mason', 'View', 'Scroll']) {
    assert.ok(classes.includes(`${javaNamespace}/${name}.class`), `Missing baseline ${name}`);
  }
  for (const [feature, surface] of Object.entries(capabilities)) {
    for (const name of surface.classes) {
      assert.equal(classes.includes(`${javaNamespace}/${name}.class`), enabled.has(feature), `Native class ${name}`);
      if (name !== 'Details') {
        assert.equal(bridgeClasses.has(`${javaNamespace}/${name}`), enabled.has(feature), `Bridge declaration ${name}`);
      }
    }
    for (const name of surface.exports ?? []) {
      const exported = new RegExp(`export \\{[^}]*\\b${name}\\b[^}]*\\}`);
      assert.equal(exported.test(root), enabled.has(feature), `TypeScript export ${name}`);
      assert.equal(exported.test(js), enabled.has(feature), `Android JS export ${name}`);
    }
    for (const name of surface.modules ?? []) {
      assert.equal(inventory.includes(`package/${name}/index.android.js`), enabled.has(feature), `Android subpath ${name}`);
    }
  }
  assert.equal(inventory.includes('package/web.js'), enabled.has('web-elements'));
  assert.equal(/\bget innerHTML\(\)/.test(getFile('common.js').toString()), enabled.has('html'));
  console.log(`Verified packed Android MasonKit (${features.join(', ') || 'layout'}), ${aarBytes.length} AAR bytes.`);
} finally {
  rmSync(scratch, { force: true, recursive: true });
}
