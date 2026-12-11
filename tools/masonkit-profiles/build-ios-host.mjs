import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, resolve } from 'node:path';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { workspaceRoot } from './sources.mjs';
import { iosSourceRoot, iosHostFiles, iosInputFiles, projectIosSource, projectIosRichSources, projectIosRichSource, backgroundGlyphProtocol } from './ios-sources.mjs';
import { readMasonFeatureSelection, masonFeatures } from './feature-selection.mjs';

const features = readMasonFeatureSelection(process.env.MASONKIT_FEATURES);
const full = features.length === masonFeatures.length;
const images = features.includes('images');
const inputs = features.includes('inputs');
const rich = features.includes('rich-text');
const name = ['layout', ...features].join('-');
const work = resolve(workspaceRoot, 'tmp/masonkit-ios-profiles', name);
const native = resolve(workspaceRoot, 'dist/native/masonkit-ios-profiles', name);
const stage = resolve(work, 'Mason');
const source = dirname(iosSourceRoot);
mkdirSync(work, { recursive: true });
rmSync(stage, { recursive: true, force: true });
cpSync(source, stage, { recursive: true });

const project = resolve(stage, 'Mason.xcodeproj', 'project.pbxproj');
let pbx = readFileSync(project, 'utf8').replaceAll('$(SRCROOT)/../../../../../target/', resolve(workspaceRoot, 'target') + '/');
if (!full) {
  const files = readdirSync(resolve(stage, 'Mason'), { recursive: true });
  const retained = rich ? projectIosRichSources(features, files) :
    [...iosHostFiles, ...(images ? ['Img.swift'] : []), ...(inputs ? iosInputFiles : [])];
  const keep = new Set(retained);
  const basenames = new Set(retained.map((file) => basename(file)));
  // Xcode discovers members of synchronized source groups from the staged tree.
  for (const file of files) {
    if (file.endsWith('.swift') && !keep.has(file)) {
      rmSync(resolve(stage, 'Mason', file));
    }
  }
  pbx = pbx.split('\n').filter((line) => {
    const reference = line.match(/^\s+[A-Fa-f0-9]+ \/\* (\S+\.swift) in Sources \*\/,\s*$/);
    return !reference || basenames.has(reference[1]);
  }).join('\n');
  const shared = ['ClipPath.swift', 'MasonPointerEvents.swift', 'NSCMason.swift', 'MasonNode.swift', 'MasonElement.swift',
    'Extensions.swift', 'MasonUIView.swift', 'MasonStyle.swift', 'NodeUtils.swift', 'MasonPositioning.swift', 'text/TextEngine.swift',
    'text/MasonText.swift', 'Details.swift', 'HTMLParser.swift'];
  for (const file of rich ? shared.filter((file) => keep.has(file)) : iosHostFiles) {
    const text = rich ? projectIosRichSource(file, features) : projectIosSource(file, { images, inputs });
    writeFileSync(resolve(stage, 'Mason', file), text + (!rich && file === 'Background.swift' ? '\n' + backgroundGlyphProtocol : ''));
  }
}
writeFileSync(project, pbx);
writeFileSync(resolve(stage, 'pre-build.sh'), '#!/bin/sh\n# The profile builder supplies the Rust engine and uses the checked-in headers.\n');

const slices = [
  { sdk: 'iphoneos', platform: 'iOS', targets: ['aarch64-apple-ios'] },
  { sdk: 'iphonesimulator', platform: 'iOS Simulator', targets: ['aarch64-apple-ios-sim', 'x86_64-apple-ios'] },
];
const frameworks = [];
for (const { sdk, platform, targets } of slices) {
  for (const target of targets) {
    execFileSync('mbx', ['build', '-p', 'mason-ios', '--target', target, '--release'], {
      cwd: workspaceRoot, stdio: 'inherit', env: { ...process.env, MBX_TARGET_VIEWS: '0' },
    });
  }
  const products = resolve(work, 'products');
  const framework = resolve(products, `Release-${sdk}/Mason.framework`);
  const archs = targets.map((target) => target.startsWith('aarch64') ? 'arm64' : 'x86_64');
  execFileSync('xcodebuild', [
    '-project', resolve(stage, 'Mason.xcodeproj'), '-scheme', 'Mason', '-configuration', 'Release',
    '-sdk', sdk, '-destination', `generic/platform=${platform}`, '-derivedDataPath', resolve(work, 'derived'),
    `BUILD_DIR=${products}`, `ARCHS=${archs.join(' ')}`, 'ONLY_ACTIVE_ARCH=NO',
    'BUILD_LIBRARY_FOR_DISTRIBUTION=YES', 'CODE_SIGNING_ALLOWED=NO', '-quiet', 'build',
  ], { stdio: 'inherit', cwd: workspaceRoot });
  const header = readFileSync(resolve(framework, 'Headers/Mason-Swift.h'), 'utf8');
  assert.match(header, /createScrollView/);
  assert.equal(/@interface MasonImg\b/.test(header), images);
  assert.equal(/@interface MasonText\b/.test(header), rich);
  assert.equal(/@interface MasonInput\b/.test(header), inputs);
  frameworks.push(framework);
}
mkdirSync(native, { recursive: true });
const xcframework = resolve(native, 'Mason.xcframework');
rmSync(xcframework, { recursive: true, force: true });
execFileSync('xcodebuild', [
  '-create-xcframework', ...frameworks.flatMap((framework) => ['-framework', framework]), '-output', xcframework,
], { stdio: 'inherit' });
writeFileSync(resolve(native, 'manifest.json'), JSON.stringify({
  features, slices: slices.map(({ sdk, targets }, index) => ({
    sdk, targets, sha256: createHash('sha256').update(readFileSync(resolve(frameworks[index], 'Mason'))).digest('hex'),
  })),
}, null, 2) + '\n');
