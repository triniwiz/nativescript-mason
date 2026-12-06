const prerequisites = Object.freeze({
  inputs: [],
  'rich-text': [],
  images: [],
  buttons: ['rich-text'],
  lists: ['rich-text'],
  'web-elements': ['rich-text'],
  html: ['web-elements'],
});

export const masonFeatures = Object.freeze(Object.keys(prerequisites));

/** Normalize a downstream framework preset before selecting native and JS artifacts. */
export function resolveMasonFeatures(selection = {}) {
  if (!selection || typeof selection !== 'object' || Array.isArray(selection)) {
    throw new Error('Mason feature selection must be an object.');
  }

  for (const option of Object.keys(selection)) {
    if (!['preset', 'enable', 'disable'].includes(option)) throw new Error(`Unknown Mason selection option: ${option}`);
  }

  const { preset = 'full', enable = [], disable = [] } = selection;
  if (preset !== 'layout' && preset !== 'full') throw new Error(`Unknown Mason preset: ${preset}`);
  for (const [option, features] of Object.entries({ enable, disable })) {
    if (!Array.isArray(features)) throw new Error(`Mason ${option} must be an array of features.`);
    for (const feature of features) {
      if (!masonFeatures.includes(feature)) throw new Error(`Unknown Mason feature: ${feature}`);
    }
  }

  const excluded = new Set(disable);
  const resolved = new Set();
  function include(feature, requiredBy) {
    if (excluded.has(feature)) {
      throw new Error(requiredBy
        ? `Mason feature ${requiredBy} requires ${feature}, which was disabled.`
        : `Mason feature ${feature} was both enabled and disabled.`);
    }
    if (resolved.has(feature)) return;
    for (const dependency of prerequisites[feature]) include(dependency, feature);
    resolved.add(feature);
  }

  if (preset === 'full') {
    for (const feature of masonFeatures) {
      if (!excluded.has(feature)) include(feature);
    }
  }
  for (const feature of enable) include(feature);
  return masonFeatures.filter((feature) => resolved.has(feature));
}

export function readMasonFeatureSelection(value) {
  return resolveMasonFeatures(value === undefined ? undefined : JSON.parse(value));
}
