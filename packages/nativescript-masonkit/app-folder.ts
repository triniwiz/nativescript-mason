/** The folder `~/` in url()s names: core's app folder unless `setAppFolder` moves it. */
import { knownFolders } from '@nativescript/core';

let override: string | null = null;

/** Point `~/` at `path`; `null` goes back to the app folder core reports. */
export function setAppFolder(path: string | null): void {
  override = path;
  if (__ANDROID__) (org.nativescript.mason.masonkit.Mason.getShared() as any).setAppFolder(path);
  if (__APPLE__) (NSCMason as any).appFolder = path;
}

export function appFolder(): string {
  if (override != null) return override;
  const app = knownFolders?.currentApp?.()?.path ?? '';
  if (!__WINDOWS__ || !app) return app;
  // Core's currentApp() is the package's app\ folder; older cores gave the package root.
  return /[\\/]app[\\/]?$/i.test(app) ? app.replace(/[\\/]$/, '') : app + '\\app';
}
