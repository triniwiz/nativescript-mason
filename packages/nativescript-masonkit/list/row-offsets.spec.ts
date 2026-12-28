import { describe, expect, it } from 'vitest';
import { RowOffsets } from './row-offsets';

describe('RowOffsets', () => {
  it('estimates what has not been measured', () => {
    const rows = new RowOffsets(40);
    rows.resize(10);
    rows.set(2, 100);
    expect([rows.offset(2), rows.offset(3), rows.offset(10)]).toEqual([80, 180, 460]);
    expect([-5, 0, 79, 80, 179, 180, 459, 460, 1e9].map((y) => rows.indexAt(y))).toEqual([0, 0, 1, 2, 2, 3, 9, 9, 9]);
    expect(rows.average).toBe(100);
    rows.set(2, 60);
    expect(rows.offset(10)).toBe(420);
  });

  it('agrees with a plain sum at any length', () => {
    for (const length of [1, 2, 3, 7, 8, 9, 100]) {
      const rows = new RowOffsets(10);
      rows.resize(length);
      const sizes = Array.from({ length }, (_, i) => (i % 3 ? (i * 7) % 23 : undefined));
      sizes.forEach((size, i) => size !== undefined && rows.set(i, size));
      let y = 0;
      sizes.forEach((size, i) => {
        expect(rows.offset(i)).toBe(y);
        if (size ?? 10) expect(rows.indexAt(y)).toBe(i);
        y += size ?? 10;
      });
      expect(rows.offset(length)).toBe(y);
    }
  });

  it('keeps measured heights with their rows', () => {
    const rows = new RowOffsets(10);
    rows.resize(5);
    rows.set(1, 50);
    rows.splice(0, 0, 2);
    expect([rows.length, rows.offset(3), rows.offset(4)]).toEqual([7, 30, 80]);
    rows.splice(3, 1, 0);
    expect([rows.length, rows.offset(6)]).toEqual([6, 60]);
    expect(rows.measuredTo(1)).toBe(false);
    rows.resize(2);
    expect(rows.offset(2)).toBe(20);
  });

  it('is empty without rows', () => {
    const rows = new RowOffsets(10);
    expect([rows.offset(0), rows.indexAt(50), rows.average]).toEqual([0, 0, 10]);
  });

  it('ignores non-finite sizes and clamps negative sizes to zero', () => {
    const rows = new RowOffsets(40);
    rows.resize(5);
    rows.set(1, 60);
    rows.set(1, NaN);
    rows.set(2, NaN);
    rows.set(3, Infinity);
    rows.set(4, -Infinity);
    expect([rows.offset(2), rows.offset(5), rows.average]).toEqual([100, 220, 60]);
    rows.set(2, -25);
    expect([rows.offset(3), rows.offset(5), rows.indexAt(100)]).toEqual([100, 180, 3]);
    rows.set(1, -10);
    expect([rows.offset(2), rows.offset(5)]).toEqual([40, 120]);
    rows.set(-1, 50);
    rows.set(5, 50);
    expect(rows.offset(5)).toBe(120);
  });

  it('tracks measuredTo boundaries and zero-height average fallback', () => {
    const rows = new RowOffsets(15);
    rows.resize(3);
    expect(rows.measuredTo(0)).toBe(true);
    expect(rows.measuredTo(1)).toBe(false);
    rows.set(0, 0);
    rows.set(1, 0);
    expect(rows.measuredTo(2)).toBe(true);
    expect(rows.measuredTo(3)).toBe(false);
    expect(rows.average).toBe(15);
    rows.set(2, 30);
    expect(rows.measuredTo(3)).toBe(true);
    expect(rows.average).toBe(10);
    rows.splice(1, 0, 1);
    expect(rows.measuredTo(2)).toBe(false);
    rows.resize(0);
    expect([rows.length, rows.offset(0), rows.average]).toEqual([0, 0, 15]);
  });
});
