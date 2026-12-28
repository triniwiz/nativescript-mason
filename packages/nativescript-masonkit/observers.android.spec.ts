import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setScreenScale } from '../../tools/testing/mason-test-kit/ns-layout';
import { IntersectionObserver } from './intersection-observer';
import { ResizeObserver } from './resize-observer';
import { isMasonView_, native_ } from './symbols';

interface Box {
  at?: [number, number, number, number];
  offset?: number[];
}

const runtimeOrg = (globalThis as any).org;
const sides = [1, 1, 1, 1, 10, 20, 10, 20];

beforeEach(() => {
  vi.useFakeTimers();
  const Geometry = {
    clientRects: (box: Box) => box.at?.join(' ') ?? '',
    offsetBox: (box: Box) => [0, 0, box.at?.[2] ?? 0, box.at?.[3] ?? 0, ...(box.offset ?? [0, 0, 0, 0, 0, 0, 0, 0])].join(' '),
  };
  (globalThis as any).org = { nativescript: { mason: { masonkit: { Geometry } } } };
});

afterEach(() => {
  vi.useRealTimers();
  (globalThis as any).org = runtimeOrg;
});

function element(at?: Box['at'], parent?: any, offset?: number[]): any {
  const heard: Record<string, () => void> = {};
  return {
    [isMasonView_]: true,
    [native_]: { at, offset },
    parent,
    heard,
    on: (name: string, act: () => void) => (heard[name] = act),
    off: (name: string) => delete heard[name],
  };
}

describe('ResizeObserver', () => {
  it('reports a size when observing starts, and again only when it changes', () => {
    const seen = vi.fn();
    const target = element([5, 6, 142, 82], undefined, sides);
    const observer = new ResizeObserver(seen);
    observer.observe(target);
    expect(seen).not.toHaveBeenCalled();
    vi.runAllTimers();
    expect(seen).toHaveBeenCalledTimes(1);
    const [entry] = seen.mock.calls[0][0];
    expect(entry.target).toBe(target);
    expect(entry.contentRect.toJSON()).toMatchObject({ x: 20, y: 10, width: 100, height: 60 });
    expect([entry.contentBoxSize, entry.borderBoxSize]).toEqual([[{ inlineSize: 100, blockSize: 60 }], [{ inlineSize: 142, blockSize: 82 }]]);

    target.heard.layoutChanged();
    vi.runAllTimers();
    expect(seen).toHaveBeenCalledTimes(1);
    target[native_].at = [5, 6, 152, 82];
    target.heard.layoutChanged();
    target.heard.layoutChanged();
    vi.runAllTimers();
    expect(seen).toHaveBeenCalledTimes(2);
    observer.disconnect();
    expect(target.heard).toEqual({});
  });

  it('rejects a box it does not know', () => {
    expect(() => new ResizeObserver(vi.fn()).observe(element(), { box: 'margin-box' as never })).toThrow(TypeError);
    expect(() => new ResizeObserver(null as never)).toThrow(TypeError);
  });

  it('swaps inline and block sizes in vertical-rl', () => {
    const seen = vi.fn();
    const target = element([0, 0, 142, 82], undefined, sides);
    target._styleHelper = { writingMode: 'vertical-rl' };
    const observer = new ResizeObserver(seen);
    observer.observe(target);
    vi.runAllTimers();
    const [entry] = seen.mock.calls[0][0];
    expect(entry.contentBoxSize).toEqual([{ inlineSize: 60, blockSize: 100 }]);
    expect(entry.borderBoxSize).toEqual([{ inlineSize: 82, blockSize: 142 }]);
    observer.disconnect();
  });

  it('scales device-pixel-content-box across screen scales', () => {
    for (const scale of [1, 2, 3]) {
      setScreenScale(scale);
      const seen = vi.fn();
      const target = element([0, 0, 142, 82], undefined, sides);
      const observer = new ResizeObserver(seen);
      observer.observe(target, { box: 'device-pixel-content-box' });
      vi.runAllTimers();
      const [entry] = seen.mock.calls[0][0];
      expect(entry.devicePixelContentBoxSize).toEqual([{ inlineSize: Math.round(100 * scale), blockSize: Math.round(60 * scale) }]);
      observer.disconnect();
    }
  });

  it('reports an initial observation for a 0x0 element and skips unchanged repeats', () => {
    const seen = vi.fn();
    const target = element([0, 0, 0, 0]);
    const observer = new ResizeObserver(seen);
    observer.observe(target);
    vi.runAllTimers();
    expect(seen).toHaveBeenCalledTimes(1);
    const [entry] = seen.mock.calls[0][0];
    expect([entry.contentBoxSize, entry.borderBoxSize]).toEqual([[{ inlineSize: 0, blockSize: 0 }], [{ inlineSize: 0, blockSize: 0 }]]);
    target.heard.layoutChanged();
    vi.runAllTimers();
    expect(seen).toHaveBeenCalledTimes(1);
  });

  it('waits for the first layout instead of reporting 0x0', () => {
    const seen = vi.fn();
    const target = element();
    new ResizeObserver(seen).observe(target);
    vi.advanceTimersByTime(20);
    expect(seen).not.toHaveBeenCalled();
    target[native_].at = [0, 0, 100, 50];
    target.heard.layoutChanged();
    vi.runAllTimers();
    expect(seen.mock.calls.map(([[entry]]) => entry.contentBoxSize)).toEqual([[{ inlineSize: 100, blockSize: 50 }]]);
  });

  it('reports 0x0 at once when a laid out element is hidden', () => {
    const seen = vi.fn();
    const target = element([0, 0, 100, 50]);
    new ResizeObserver(seen).observe(target);
    vi.runAllTimers();
    target[native_].at = [0, 0, 0, 0];
    target.heard.layoutChanged();
    vi.advanceTimersByTime(1);
    expect(seen).toHaveBeenCalledTimes(2);
  });

  it('forgets an unsized element that is no longer observed', () => {
    const seen = vi.fn();
    const observer = new ResizeObserver(seen);
    observer.observe(element());
    vi.advanceTimersByTime(1);
    observer.disconnect();
    vi.runAllTimers();
    expect(seen).not.toHaveBeenCalled();
  });
});

describe('IntersectionObserver', () => {
  function scroller(target: [number, number, number, number]) {
    const root = element([0, 0, 100, 100]);
    root._styleHelper = { overflowX: 'hidden', overflowY: 'scroll' };
    return { root, item: element(target, root) };
  }

  const ratios = (seen: ReturnType<typeof vi.fn>) => seen.mock.calls.flatMap(([entries]) => entries.map((e: any) => [e.isIntersecting, e.intersectionRatio]));

  it('reports each threshold a scroll crosses', () => {
    const seen = vi.fn();
    const { root, item } = scroller([0, 150, 100, 40]);
    new IntersectionObserver(seen, { root, threshold: [0, 0.5, 1] }).observe(item);
    const scrollTo = (y: number) => {
      item[native_].at = [0, y, 100, 40];
      root.heard.scroll();
      vi.runAllTimers();
    };
    vi.runAllTimers();
    for (const y of [120, 90, 85, 80, 70, 60, 20, -40, -41]) scrollTo(y);
    expect(ratios(seen)).toEqual([
      [false, 0],
      [true, 0.25],
      [true, 0.5],
      [true, 1],
      [true, 0],
      [false, 0],
    ]);
  });

  it('grows the root by its margin', () => {
    const seen = vi.fn();
    const { root, item } = scroller([0, 120, 100, 40]);
    new IntersectionObserver(seen, { root, rootMargin: '0px 0px 30%' }).observe(item);
    vi.runAllTimers();
    const [entry] = seen.mock.calls[0][0];
    expect([entry.isIntersecting, entry.rootBounds.height, entry.intersectionRect.height]).toEqual([true, 130, 10]);
  });

  it('stops listening once nothing is observed', () => {
    const { root, item } = scroller([0, 0, 100, 40]);
    const observer = new IntersectionObserver(vi.fn(), { root });
    observer.observe(item);
    observer.unobserve(item);
    expect([root.heard, item.heard]).toEqual([{}, {}]);
  });

  it('reads each view once a check, however many targets share it', () => {
    const { Geometry } = (globalThis as any).org.nativescript.mason.masonkit;
    const rects = vi.spyOn(Geometry, 'clientRects');
    const offsets = vi.spyOn(Geometry, 'offsetBox');
    const { root, item: list } = scroller([0, 0, 100, 400]);
    list._styleHelper = { overflowX: 'hidden', overflowY: 'hidden' };
    const items = Array.from({ length: 10 }, (_, i) => element([0, i * 40, 100, 40], list));
    const seen = vi.fn();
    const observer = new IntersectionObserver(seen, { root });
    for (const item of items) observer.observe(item);
    vi.runAllTimers();
    expect(seen.mock.calls[0][0].filter((e: any) => e.isIntersecting)).toHaveLength(3);
    expect([rects.mock.calls.length, offsets.mock.calls.length]).toEqual([12, 2]);
  });

  it('follows a target moved to another parent', () => {
    const seen = vi.fn();
    const { root, item } = scroller([0, 0, 100, 40]);
    const other = element([0, 0, 100, 100], root);
    const observer = new IntersectionObserver(seen, { root });
    observer.observe(item);
    vi.runAllTimers();
    item.parent = other;
    item.heard.loaded();
    vi.runAllTimers();
    item[native_].at = [0, 150, 100, 40];
    other.heard.layoutChanged();
    vi.runAllTimers();
    expect(ratios(seen)).toEqual([
      [true, 1],
      [false, 0],
    ]);
    observer.unobserve(item);
    vi.runAllTimers();
    expect([root.heard, other.heard, item.heard]).toEqual([{}, {}, {}]);
  });

  it('reads its options as the web does', () => {
    const observer = new IntersectionObserver(vi.fn(), { rootMargin: '1px 2%', threshold: [1, 0] });
    expect([observer.rootMargin, observer.thresholds]).toEqual(['1px 2% 1px 2%', [0, 1]]);
    expect(new IntersectionObserver(vi.fn(), { rootMargin: '5px' }).rootMargin).toBe('5px 5px 5px 5px');
    expect(new IntersectionObserver(vi.fn(), { rootMargin: '1px 2px 3px' }).rootMargin).toBe('1px 2px 3px 2px');
    expect(new IntersectionObserver(vi.fn(), { rootMargin: '1px 2px 3px 4px' }).rootMargin).toBe('1px 2px 3px 4px');
    expect(() => new IntersectionObserver(vi.fn(), { rootMargin: '1em' })).toThrow(SyntaxError);
    expect(() => new IntersectionObserver(vi.fn(), { threshold: 2 })).toThrow(RangeError);
    expect(() => new IntersectionObserver(vi.fn(), { threshold: -0.1 })).toThrow(RangeError);
    expect(() => new IntersectionObserver(vi.fn(), { threshold: Number.NaN })).toThrow(RangeError);
    expect(() => new IntersectionObserver(null as never)).toThrow(TypeError);
  });

  it('returns an empty queue before flush and clears listeners on disconnect()', () => {
    const seen = vi.fn();
    const { root, item } = scroller([0, 0, 100, 40]);
    const observer = new IntersectionObserver(seen, { root });
    observer.observe(item);
    expect(observer.takeRecords()).toEqual([]);
    vi.runAllTimers();
    expect(seen).toHaveBeenCalledTimes(1);
    observer.disconnect();
    expect([root.heard, item.heard]).toEqual([{}, {}]);
  });
});
