import { DOMRect, unionOf } from './dom-rect';
import { clientRects, coalesced, nativeOf, offsetBox } from './geometry';
import type { Target } from './geometry';
import { isMasonView_ } from './symbols';

export interface IntersectionObserverInit {
  /** The scroll container to measure against; the page when left out. */
  root?: Target | null;
  /** As `margin`, in px or %, added around the root. */
  rootMargin?: string;
  threshold?: number | number[];
}

export interface IntersectionObserverEntry {
  readonly target: Target;
  readonly time: number;
  readonly rootBounds: DOMRect | null;
  readonly boundingClientRect: DOMRect;
  readonly intersectionRect: DOMRect;
  readonly intersectionRatio: number;
  readonly isIntersecting: boolean;
}

export type IntersectionObserverCallback = (entries: IntersectionObserverEntry[], observer: IntersectionObserver) => void;

interface Side {
  value: number;
  percent: boolean;
}

interface Observation {
  /** The threshold last reported; -1 before the first report. */
  step: number;
  intersecting: boolean;
}

interface Edges {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

const MOVES = ['scroll', 'layoutChanged'];
const ATTACHES = ['loaded', 'unloaded'];
const EVERYWHERE: Edges = { left: -Infinity, top: -Infinity, right: Infinity, bottom: Infinity };

function parseMargin(text: string): Side[] {
  const sides = (text.trim() || '0px').split(/\s+/).map((part) => {
    const match = /^(-?(?:\d+\.?\d*|\.\d+))(px|%)$/.exec(part) ?? (/^-?0$/.test(part) ? ['', '0', 'px'] : null);
    if (!match) throw new SyntaxError(`rootMargin takes px and percentages, not "${part}"`);
    return { value: parseFloat(match[1]), percent: match[2] === '%' };
  });
  if (sides.length > 4) throw new SyntaxError(`rootMargin has more than four values: "${text}"`);
  const [top, right = top, bottom = top, left = right] = sides;
  return [top, right, bottom, left];
}

function parseThresholds(threshold: number | number[] = 0): number[] {
  const list = (Array.isArray(threshold) ? threshold : [threshold]).map(Number);
  if (list.some((t) => !(t >= 0 && t <= 1))) throw new RangeError('A threshold is a number from 0 to 1');
  return list.length ? list.sort((a, b) => a - b) : [0];
}

/** What both show; null when they don't even touch. */
function intersect(a: Edges, b: Edges): Edges | null {
  const left = Math.max(a.left, b.left);
  const top = Math.max(a.top, b.top);
  const right = Math.min(a.right, b.right);
  const bottom = Math.min(a.bottom, b.bottom);
  return right < left || bottom < top ? null : { left, top, right, bottom };
}

function clips(view: any): boolean {
  if (!view[isMasonView_]) return typeof view.scrollableHeight === 'number';
  const style = view._styleHelper;
  return !!style && [style.overflowX, style.overflowY].some((value) => value !== undefined && value !== 'visible');
}

function paddingRect(view: any, { x, y, width, height }: DOMRect): DOMRect {
  const { border } = offsetBox(view);
  return new DOMRect(x + border[3], y + border[0], Math.max(0, width - border[1] - border[3]), Math.max(0, height - border[0] - border[2]));
}

/** Reports when elements come into view in a scroll container or on the page, and leave it. */
export class IntersectionObserver {
  readonly root: Target | null;
  readonly rootMargin: string;
  readonly thresholds: ReadonlyArray<number>;
  private _margin: Side[];
  private _targets = new Map<Target, Observation>();
  private _watched = new Set<any>();
  private _queue: IntersectionObserverEntry[] = [];
  private _check: () => void;
  private _attach: () => void;
  private _stale = false;

  constructor(callback: IntersectionObserverCallback, options: IntersectionObserverInit = {}) {
    if (typeof callback !== 'function') throw new TypeError('IntersectionObserver needs a callback');
    this.root = options.root ?? null;
    this._margin = parseMargin(options.rootMargin ?? '0px');
    this.rootMargin = this._margin.map((side) => `${side.value}${side.percent ? '%' : 'px'}`).join(' ');
    this.thresholds = parseThresholds(options.threshold);
    this._check = coalesced(() => {
      this._update();
      const entries = this.takeRecords();
      if (entries.length) callback.call(this, entries, this);
    });
    this._attach = () => {
      this._stale = true;
      this._check();
    };
  }

  observe(target: Target): void {
    if (this._targets.has(target)) return;
    this._targets.set(target, { step: -1, intersecting: false });
    this._attach();
  }

  unobserve(target: Target): void {
    if (this._targets.delete(target)) this._attach();
  }

  disconnect(): void {
    this._targets.clear();
    this._queue = [];
    this._watch();
  }

  takeRecords(): IntersectionObserverEntry[] {
    return this._queue.splice(0);
  }

  /** Listens to every view whose scrolling or layout can move a target. */
  private _watch() {
    const views = new Set<any>();
    for (const target of this._targets.keys()) for (let at: any = target; at && !views.has(at); at = at.parent) views.add(at);
    for (const view of this._watched) if (!views.has(view)) this._listen(view, 'off');
    for (const view of views) if (!this._watched.has(view)) this._listen(view, 'on');
    this._watched = views;
    this._stale = false;
  }

  private _listen(view: any, how: 'on' | 'off') {
    for (const name of MOVES) view[how](name, this._check);
    for (const name of ATTACHES) view[how](name, this._attach);
  }

  private _rootBounds(target: any): DOMRect | null {
    let root: any = this.root;
    if (!root) for (let at = target; at; at = at.parent) if (nativeOf(at)) root = at;
    const rects = root ? clientRects(root) : [];
    if (!rects.length) return null;
    const box = unionOf(rects);
    const rect = this.root && clips(root) ? paddingRect(root, box) : box;
    const [top, right, bottom, left] = this._margin.map((side, i) => (side.percent ? ((i % 2 ? rect.width : rect.height) * side.value) / 100 : side.value));
    return new DOMRect(rect.x - left, rect.y - top, rect.width + left + right, rect.height + top + bottom);
  }

  private _update() {
    if (this._stale) this._watch();
    const bounds = new Map<any, DOMRect | null>();
    const clipped = new Map<any, Edges | null>();
    for (const [target, seen] of this._targets) {
      const page = this.root ?? (target as any).page ?? null;
      let rootBounds = bounds.get(page);
      if (rootBounds === undefined) bounds.set(page, (rootBounds = this._rootBounds(target)));
      const rects = clientRects(target);
      const rect = unionOf(rects);
      const clip = rects.length && rootBounds ? this._clip((target as any).parent, clipped) : null;
      const inside = clip && intersect(rect, clip);
      const visible = inside && intersect(inside, rootBounds!);
      const area = rect.width * rect.height;
      const ratio = !visible ? 0 : area ? Math.min(1, ((visible.right - visible.left) * (visible.bottom - visible.top)) / area) : 1;
      let step = 0;
      if (visible) while (step < this.thresholds.length && this.thresholds[step] <= ratio) step++;
      const intersecting = !!visible;
      if (step === seen.step && intersecting === seen.intersecting) continue;
      seen.step = step;
      seen.intersecting = intersecting;
      this._queue.push({
        target,
        time: Date.now(),
        rootBounds,
        boundingClientRect: rect,
        intersectionRect: visible ? new DOMRect(visible.left, visible.top, visible.right - visible.left, visible.bottom - visible.top) : new DOMRect(),
        intersectionRatio: ratio,
        isIntersecting: intersecting,
      });
    }
  }

  /** What `view` and the views around it leave visible, up to the root; `known` holds the answers of one check. */
  private _clip(view: any, known: Map<any, Edges | null>): Edges | null {
    // A root the target isn't inside sees nothing of it.
    if (!view) return this.root ? null : EVERYWHERE;
    if (view === this.root) return EVERYWHERE;
    let clip = known.get(view);
    if (clip !== undefined) return clip;
    clip = this._clip(view.parent, known);
    if (clip && clips(view)) {
      const rects = clientRects(view);
      if (rects.length) clip = intersect(clip, paddingRect(view, unionOf(rects)));
    }
    known.set(view, clip);
    return clip;
  }
}
