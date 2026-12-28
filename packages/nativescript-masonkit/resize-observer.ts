import { displayDensity } from './display-density';
import { DOMRect } from './dom-rect';
import { coalesced, offsetBox } from './geometry';
import type { Target } from './geometry';

export interface ResizeObserverSize {
  readonly inlineSize: number;
  readonly blockSize: number;
}

export type ResizeObserverBox = 'content-box' | 'border-box' | 'device-pixel-content-box';

export interface ResizeObserverEntry {
  readonly target: Target;
  /** The content box; `x` and `y` are its left and top padding. */
  readonly contentRect: DOMRect;
  readonly borderBoxSize: ReadonlyArray<ResizeObserverSize>;
  readonly contentBoxSize: ReadonlyArray<ResizeObserverSize>;
  readonly devicePixelContentBoxSize: ReadonlyArray<ResizeObserverSize>;
}

export type ResizeObserverCallback = (entries: ResizeObserverEntry[], observer: ResizeObserver) => void;

const SIZES = { 'content-box': 'contentBoxSize', 'border-box': 'borderBoxSize', 'device-pixel-content-box': 'devicePixelContentBoxSize' } as const;

/** How long an element without a size has to be laid out before it is reported as 0x0. */
const FIRST_LAYOUT_MS = 100;

interface Observation {
  box: ResizeObserverBox;
  /** Unset until a first 0x0 is known not to be a layout that is still to come. */
  settled?: boolean;
  inlineSize: number;
  blockSize: number;
}

function measure(target: any): ResizeObserverEntry {
  const { width, height, border, padding } = offsetBox(target);
  const contentWidth = Math.max(0, width - border[1] - border[3] - padding[1] - padding[3]);
  const contentHeight = Math.max(0, height - border[0] - border[2] - padding[0] - padding[2]);
  const vertical = String(target._styleHelper?.writingMode ?? '').startsWith('vertical');
  const size = (w: number, h: number) => [vertical ? { inlineSize: h, blockSize: w } : { inlineSize: w, blockSize: h }];
  const density = displayDensity();
  return {
    target,
    contentRect: new DOMRect(padding[3], padding[0], contentWidth, contentHeight),
    borderBoxSize: size(width, height),
    contentBoxSize: size(contentWidth, contentHeight),
    devicePixelContentBoxSize: size(Math.round(contentWidth * density), Math.round(contentHeight * density)),
  };
}

/** Reports elements, and any NativeScript view, whose size changed in a layout. */
export class ResizeObserver {
  private _targets = new Map<Target, Observation>();
  private _check: () => void;

  constructor(callback: ResizeObserverCallback) {
    if (typeof callback !== 'function') throw new TypeError('ResizeObserver needs a callback');
    this._check = coalesced(() => {
      const entries: ResizeObserverEntry[] = [];
      for (const [target, seen] of this._targets) {
        const entry = measure(target);
        const [{ inlineSize, blockSize }] = entry[SIZES[seen.box]];
        if (inlineSize === seen.inlineSize && blockSize === seen.blockSize) continue;
        if (!inlineSize && !blockSize && Number.isNaN(seen.inlineSize) && !seen.settled) {
          this._settle(seen);
          continue;
        }
        seen.inlineSize = inlineSize;
        seen.blockSize = blockSize;
        entries.push(entry);
      }
      if (entries.length) callback.call(this, entries, this);
    });
  }

  private _settle(seen: Observation): void {
    if (seen.settled === false) return;
    seen.settled = false;
    setTimeout(() => {
      seen.settled = true;
      this._check();
    }, FIRST_LAYOUT_MS);
  }

  observe(target: Target, options?: { box?: ResizeObserverBox }): void {
    const box = options?.box ?? 'content-box';
    if (!(box in SIZES)) throw new TypeError(`"${box}" is not a box ResizeObserver can observe`);
    const seen = this._targets.get(target);
    if (seen?.box === box) return;
    if (!seen) (target as any).on('layoutChanged', this._check);
    this._targets.set(target, { box, inlineSize: NaN, blockSize: NaN });
    this._check();
  }

  unobserve(target: Target): void {
    if (this._targets.delete(target)) (target as any).off('layoutChanged', this._check);
  }

  disconnect(): void {
    for (const target of [...this._targets.keys()]) this.unobserve(target);
  }
}
