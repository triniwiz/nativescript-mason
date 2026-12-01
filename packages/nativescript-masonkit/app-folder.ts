/**
 * The folder `~/` in a background or image url() resolves against.
 *
 * Defaults to the app folder core reports. Hosts that move it, such as the
 * NativeScript Preview app, can point it elsewhere with `setAppFolder`.
 */
import { knownFolders } from '@nativescript/core';

let override: string | null = null;

/** Point `~/` at `path`; `null` goes back to the app folder core reports. */
export function setAppFolder(path: string | null): void {
  override = path;
  if (__ANDROID__) (org.nativescript.mason.masonkit.Mason.getShared() as any).setAppFolder(path);
  if (__APPLE__) (NSCMason as any).appFolder = path;
}

/** The folder `~/` names now. */
export function appFolder(): string {
  if (override != null) return override;
  const app = knownFolders?.currentApp?.()?.path ?? '';
  if (!__WINDOWS__ || !app) return app;
  // Core's currentApp() is the package's app\ folder; older cores gave the package root.
  return /[\\/]app[\\/]?$/i.test(app) ? app.replace(/[\\/]$/, '') : app + '\\app';
}
