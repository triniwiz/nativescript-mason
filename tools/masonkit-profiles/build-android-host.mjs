import { copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { resolve, dirname } from 'node:path';
import { homedir } from 'node:os';
import { androidProjectRoot, fullSourceRoot } from './sources.mjs';
import { projectAndroidSources, backgroundGlyphProvider } from './android-sources.mjs';
import { projectAndroidRichSources } from './android-rich-sources.mjs';
import { androidProfile } from './android-profile.mjs';

const { features, stage, native } = androidProfile();
const project = resolve(stage, 'gradle');
const module = resolve(project, 'masonkit');
const sourceModule = resolve(androidProjectRoot, 'masonkit');
const rich = features.includes('rich-text');
const inputs = features.includes('inputs');
const images = features.includes('images');
const abis = ['arm64-v8a', 'armeabi-v7a', 'x86', 'x86_64'];
const sha256 = (file) => createHash('sha256').update(readFileSync(file)).digest('hex');

function write(name, text) {
  const filename = resolve(project, name);
  mkdirSync(dirname(filename), { recursive: true });
  writeFileSync(filename, text);
}

const packagePath = 'masonkit/src/main/java/org/nativescript/mason/masonkit';
rmSync(resolve(module, 'src/main'), { recursive: true, force: true });
const sources = rich ? projectAndroidRichSources(features) : projectAndroidSources({ images, inputs });
for (const { name, text } of sources) write(`${packagePath}/${name}`, text);
if (!rich) write(`${packagePath}/MasonBackgroundGlyphProvider.kt`, backgroundGlyphProvider);
if (inputs) cpSync(resolve(sourceModule, 'src/main/res'), resolve(module, 'src/main/res'), { recursive: true });
for (const name of ['attr.xml', 'ids.xml']) {
  write(`masonkit/src/main/res/values/${name}`, readFileSync(resolve(sourceModule, 'src/main/res/values', name)));
}
copyFileSync(resolve(sourceModule, 'src/main/AndroidManifest.xml'), resolve(module, 'src/main/AndroidManifest.xml'));
copyFileSync(resolve(sourceModule, 'consumer-rules.pro'), resolve(module, 'consumer-rules.pro'));
write('settings.gradle', `pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS); repositories { google(); mavenCentral() } }
rootProject.name = 'MasonKitProfile'
include ':masonkit'
`);
write('build.gradle', `plugins {
  id 'com.android.library' version '8.11.1' apply false
  id 'org.jetbrains.kotlin.android' version '1.9.20' apply false
}
`);
write('gradle.properties', `org.gradle.jvmargs=-Xmx2048m -Dfile.encoding=UTF-8
android.useAndroidX=true
android.nonTransitiveRClass=true
kotlin.code.style=official
`);
const dependencies = [
  'androidx.core:core-ktx:1.12.0',
  'com.google.code.gson:gson:2.13.2',
  'com.github.bumptech.glide:glide:4.16.0',
  'org.nativescript:fontmanager:1.0.20',
  ...(inputs ? ['androidx.appcompat:appcompat:1.6.1', 'androidx.activity:activity:1.10.1'] : []),
  ...(features.includes('lists') ? ['androidx.recyclerview:recyclerview:1.4.0'] : []),
];
const dependencyScript = `dependencies {\n${dependencies.map((coordinate) => `  implementation '${coordinate}'`).join('\n')}\n}\n`;
write('masonkit/build.gradle', `plugins { id 'com.android.library'; id 'org.jetbrains.kotlin.android' }
android {
  namespace 'org.nativescript.mason.masonkit'
  compileSdk 36
  defaultConfig {
    minSdk 21
    consumerProguardFiles 'consumer-rules.pro'
    ndk { abiFilters ${abis.map((abi) => `'${abi}'`).join(', ')} }
  }
  compileOptions { sourceCompatibility JavaVersion.VERSION_17; targetCompatibility JavaVersion.VERSION_17 }
  kotlinOptions { jvmTarget = '17' }
}
${dependencyScript}
`);
const sdk = process.env.ANDROID_HOME ?? process.env.ANDROID_SDK_ROOT ?? resolve(homedir(), 'Library/Android/sdk');
write('local.properties', `sdk.dir=${sdk.replaceAll('\\', '\\\\')}\n`);
cpSync(resolve(androidProjectRoot, 'gradle'), resolve(project, 'gradle'), { recursive: true });
copyFileSync(resolve(androidProjectRoot, 'gradlew'), resolve(project, 'gradlew'));

const shippedAar = resolve(fullSourceRoot, 'platforms/android/masonkit-release.aar');
// Use the engine that ships alongside the default Android library at this revision.
const jni = Object.fromEntries(abis.map((abi) => {
  const destination = resolve(module, 'src/main/jniLibs', abi);
  mkdirSync(destination, { recursive: true });
  const member = `jni/${abi}/libmasonnative.so`;
  execFileSync('unzip', ['-joq', shippedAar, member, '-d', destination]);
  return [member, sha256(resolve(destination, 'libmasonnative.so'))];
}));
execFileSync('bash', ['gradlew', '--no-daemon', '--max-workers=2', ':masonkit:assembleRelease'], {
  cwd: project, stdio: 'inherit',
  env: { ...process.env, JAVA_HOME: process.env.JAVA_HOME || execFileSync('/usr/libexec/java_home', ['-v', '21'], { encoding: 'utf8' }).trim() },
});
mkdirSync(native, { recursive: true });
const aar = resolve(native, 'masonkit-release.aar');
copyFileSync(resolve(module, 'build/outputs/aar/masonkit-release.aar'), aar);
writeFileSync(resolve(native, 'include.gradle'), dependencyScript);
writeFileSync(resolve(native, 'manifest.json'), JSON.stringify({
  features, abis, aarSha256: sha256(aar), jni,
}, null, 2) + '\n');
