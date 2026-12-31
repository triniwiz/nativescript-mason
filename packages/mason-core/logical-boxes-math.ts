import type { Style as MasonStyle } from './style';

export type LogicalBoxKind = 'sides' | 'corners' | 'axes';

// Logical sides are slots 0 block-start, 1 inline-end, 2 block-end, 3 inline-start; corners
// 0 start-start, 1 start-end, 2 end-end, 3 end-start; axes 0 inline, 1 block.
const CORNER_SIDES = [
  [0, 3],
  [0, 1],
  [2, 1],
  [2, 3],
];

/** For each physical side (top, right, bottom, left), the logical side on it, as mason-core maps margins. */
export function logicalSidesOn(writingMode: number, rtl: boolean): number[] {
  const [start, end] = rtl ? [1, 3] : [3, 1];
  switch (writingMode) {
    case 1:
      return [start, 0, end, 2];
    case 2:
      return [start, 2, end, 0];
    default:
      return [0, end, 2, start];
  }
}

/** For each physical slot of a group, the logical slot on it. */
export function logicalSlotsOn(kind: LogicalBoxKind, writingMode: number, rtl: boolean): number[] {
  if (kind === 'axes') return writingMode === 0 ? [0, 1] : [1, 0];
  const on = logicalSidesOn(writingMode, rtl);
  if (kind === 'sides') return on;
  return CORNER_SIDES.map(([v, h]) => {
    const sides = [on[v], on[h]];
    const inlineStart = sides.includes(3);
    return sides.includes(0) ? (inlineStart ? 0 : 1) : inlineStart ? 3 : 2;
  });
}

/** The writing mode and direction a view's box has: its own, else the nearest Mason ancestor's. */
export function boxFlow(view: any): [writingMode: number, rtl: boolean] {
  let writingMode = -1;
  let direction: string | undefined;
  for (let v = view; v && (writingMode < 0 || !direction); v = v.parent) {
    const style = v._styleHelper as MasonStyle | undefined;
    if (!style) continue;
    if (writingMode < 0) writingMode = style.ownWritingMode ?? -1;
    if (!direction && style.direction !== 'inherit') direction = style.direction;
  }
  return [Math.max(writingMode, 0), direction === 'rtl'];
}
