import { readdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const workspaceRoot = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
export const fullSourceRoot = resolve(workspaceRoot, 'packages/nativescript-masonkit');
export const androidProjectRoot = resolve(fullSourceRoot, 'src-native/mason-android');
const androidSources = resolve(androidProjectRoot, 'masonkit/src/main/java/org/nativescript/mason/masonkit');

export function nativeSource(name) {
  return resolve(androidSources, name);
}

export function nativeFiles(directory = androidSources, prefix = '') {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const name = prefix + entry.name;
    return entry.isDirectory() ? nativeFiles(resolve(directory, entry.name), name + '/') : [name];
  }).sort();
}

export function replaceOnce(text, before, after) {
  if (text.split(before).length !== 2) throw new Error(`Native source changed around: ${before.slice(0, 100)}`);
  return text.replace(before, after);
}
