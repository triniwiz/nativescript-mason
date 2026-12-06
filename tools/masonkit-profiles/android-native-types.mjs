import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { delimiter, relative, resolve } from 'node:path';
import { execFileSync, spawnSync } from 'node:child_process';
import { workspaceRoot } from './sources.mjs';

// Pin the SDK tool and its Java source. The patch makes Kotlin names and
// nested class namespaces valid in the emitted TypeScript declarations.
const generatorCommit = '5fcf611330bd9eb60d9bb45d5b37251980b127ab';
const sourceSha256 = 'e310fb9b7dc122bff9ae2b2ad06dfbc446f3b38099702a6107d1881b06cd9678';
const jarSha256 = '93d6ed1a4a09f2a33c09f41a323f1a36e14cbf18842211565083db71ad84ab44';
const patch = resolve(workspaceRoot, 'tools/masonkit-profiles/patches/android-dts-generator.patch');
const hash = (filename) => createHash('sha256').update(readFileSync(filename)).digest('hex');

function run(command, args, cwd = workspaceRoot) {
  const result = spawnSync(command, args, { cwd, encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 });
  if (result.error) throw result.error;
  assert.equal(result.status, 0, `${command} failed:\n${result.stdout}\n${result.stderr}`);
  return result.stdout;
}

export async function generateAndroidTypes(aar, generatedAndroid, stage) {
  const sdkVersion = '9.1.1';
  const sdkDir = resolve(workspaceRoot, 'tmp/masonkit-android-profiles/sdk', sdkVersion);
  const jar = resolve(sdkDir, 'dts-generator.jar');
  if (!existsSync(jar)) {
    mkdirSync(sdkDir, { recursive: true });
    const [packed] = JSON.parse(run('npm', ['pack', '--ignore-scripts', '--json', `@nativescript/android@${sdkVersion}`], sdkDir));
    assert.equal(packed.version, sdkVersion);
    const generator = execFileSync('tar', ['-xOzf', resolve(sdkDir, packed.filename), 'package/framework/build-tools/dts-generator.jar'], { maxBuffer: 16 * 1024 * 1024 });
    assert.equal(createHash('sha256').update(generator).digest('hex'), jarSha256);
    writeFileSync(jar, generator);
  }
  assert.equal(hash(jar), jarSha256, 'Review the generator adaptation when adopting another SDK build.');
  mkdirSync(stage, { recursive: true });
  const cached = resolve(stage, 'DtsApi.original.java');
  const sourceUrl = `https://raw.githubusercontent.com/NativeScript/android-dts-generator/${generatorCommit}/dts-generator/src/main/java/com/telerik/dts/DtsApi.java`;
  if (!existsSync(cached)) {
    const response = await fetch(sourceUrl);
    assert.ok(response.ok, `Generator source download failed: ${response.status}`);
    writeFileSync(cached, await response.text());
  }
  assert.equal(hash(cached), sourceSha256);
  const sourceDirectory = resolve(stage, 'source');
  mkdirSync(sourceDirectory, { recursive: true });
  copyFileSync(cached, resolve(sourceDirectory, 'DtsApi.java'));
  const apply = ['apply', '--no-index', `--directory=${relative(workspaceRoot, sourceDirectory)}`];
  run('git', [...apply, '--check', patch]);
  run('git', [...apply, patch]);
  const java = process.env.JAVA_HOME ?? run('/usr/libexec/java_home', ['-v', '21']).trim();
  const classes = resolve(stage, 'classes');
  mkdirSync(classes, { recursive: true });
  run(resolve(java, 'bin/javac'), ['-cp', jar, '-d', classes, resolve(sourceDirectory, 'DtsApi.java')]);
  run(resolve(java, 'bin/java'), ['-Xmx512m', '-cp', [classes, jar].join(delimiter), 'com.telerik.Main',
    '--input', aar, '--output', generatedAndroid]);
}
