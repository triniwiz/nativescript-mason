import { getMasonHost } from './host';

// Core reads the display density once per process. A density change (Settings > Display size)
// relaunches the Activity and restyles Mason's views, so Mason converts with the new value.
let changed = 0;

export function displayDensity(): number {
  return changed || getMasonHost().getDisplayDensity();
}

/** Records the density after a configuration change; host's own value is used until then. */
export function setDisplayDensity(value: number): void {
  if (value > 0 && value !== getMasonHost().getDisplayDensity()) changed = value;
  else changed = 0;
}

/** Host `layout` conversions, against the current density. */
export const masonLayout = {
  getDisplayDensity: displayDensity,
  toDevicePixels: (value: number) => value * displayDensity(),
  toDeviceIndependentPixels: (value: number) => value / displayDensity(),
};
