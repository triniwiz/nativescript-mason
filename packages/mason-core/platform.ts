/** Safe compile-time/runtime platform flags that never throw ReferenceError when bundler globals are undefined. */
export const IS_ANDROID = typeof __ANDROID__ !== 'undefined' && __ANDROID__;
export const IS_APPLE = typeof __APPLE__ !== 'undefined' && __APPLE__;
export const IS_WINDOWS = typeof __WINDOWS__ !== 'undefined' && __WINDOWS__;
export const IS_LINUX = typeof __LINUX__ !== 'undefined' && __LINUX__;
export const IS_HARMONYOS = typeof __HARMONYOS__ !== 'undefined' && __HARMONYOS__;
export const IS_DESKTOP = IS_WINDOWS || IS_LINUX || IS_HARMONYOS;
