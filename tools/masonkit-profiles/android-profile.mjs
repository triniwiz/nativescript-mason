import { resolve } from 'node:path';
import { workspaceRoot } from './sources.mjs';
import { readMasonFeatureSelection } from './feature-selection.mjs';

export function androidProfile() {
  const features = readMasonFeatureSelection(process.env.MASONKIT_FEATURES);
  const name = ['layout', ...features].join('-');
  return {
    features,
    name,
    stage: resolve(workspaceRoot, 'tmp/masonkit-android-profiles', name),
    native: resolve(workspaceRoot, 'dist/native/masonkit-android-profiles', name),
    output: resolve(workspaceRoot, 'dist/packages/masonkit-android-profiles', name),
  };
}
