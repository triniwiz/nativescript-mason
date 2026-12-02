import { describe, expect, it } from 'vitest';
import { styleUnderTest } from '../../tools/testing/mason-test-kit/style-under-test';

// The native Input takes text-shadow through SetTextShadow as written, with the current colour
// and the em and rem sizes; mason-core parses and resolves it.
function inputStyle() {
  const t = styleUnderTest();
  const calls: unknown[][] = [];
  (t.style as any).nativeView = { SetTextShadow: (...args: unknown[]) => calls.push(args) };
  return { style: t.style as any, calls };
}

describe('text-shadow on a Windows <input>', () => {
  it('hands the value to the native input as written', () => {
    const { style, calls } = inputStyle();
    const outline = '2.6px 2.6px 0 #2b2340, -2.6px -2.6px 0 #2b2340, 0 7.9px 13.2px rgba(10,6,24,.45)';
    style.textShadow = outline;
    expect(calls).toHaveLength(1);
    const [value, current, em, rem] = calls[0] as [string, number, number, number];
    expect(value).toBe(outline);
    expect(current >>> 24).toBe(0xff);
    expect(em).toBeGreaterThan(0);
    expect(rem).toBeGreaterThan(0);
  });

  it('passes none through to clear the shadow', () => {
    const { style, calls } = inputStyle();
    style.textShadow = '0 1px 0 red';
    style.textShadow = 'none';
    expect(calls).toHaveLength(2);
    expect(calls[1][0]).toBe('none');
  });

  it('keeps the value for the getter', () => {
    const { style } = inputStyle();
    style.textShadow = '0 1px 0 red';
    expect(style.textShadow).toBe('0 1px 0 red');
  });
});
