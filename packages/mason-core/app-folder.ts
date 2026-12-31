/** The folder `~/` in url()s names: host's app folder unless `setAppFolder` moves it. */
import { getMasonHost } from './host';
import { IS_ANDROID, IS_APPLE, IS_WINDOWS } from './platform';

let override: string | null = null;

/** Point `~/` at `path`; `null` goes back to the app folder host reports. */
export function setAppFolder(path: string | null): void {
  override = path;
  if (IS_ANDROID) (org.nativescript.mason.masonkit.Mason.getShared() as any).setAppFolder(path);
  if (IS_APPLE) (NSCMason as any).appFolder = path;
}

export function appFolder(): string {
  if (override != null) return override;
  const app = getMasonHost().getAppFolder() ?? '';
  if (!IS_WINDOWS || !app) return app;
  // Core's currentApp() is the package's app\ folder; older cores gave the package root.
  return /[\\/]app[\\/]?$/i.test(app) ? app.replace(/[\\/]$/, '') : app + '\\app';
}
