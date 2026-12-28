import { describe, expect, it } from 'vitest';
import { mixColors, mixFunctions, mixShadows, mixText } from './css-interpolate';

describe('mixing values', () => {
  it.each([
    ['10px', '20px', '15px'],
    ['0', '50%', '25%'],
    ['10px', '50%', 'calc(5px + 25%)'],
    ['10', '20px', '15px'],
    ['0.5turn', '90deg', '135deg'],
    ['circle(10px at 0% 0%)', 'circle(30px at 100% 50%)', 'circle(20px at 50% 25%)'],
    ['rgb(0, 0, 0)', 'rgb(100, 200, 50)', 'rgba(50, 100, 25, 1)'],
  ])('%s and %s halfway', (from, to, expected) => {
    expect(mixText(from, to)(0.5)).toBe(expected);
  });

  it.each([
    ['auto', '10px'],
    ['circle(10px)', 'inset(10px)'],
    ['10px', '10px 20px'],
    ['calc(1px + 2%)', 'calc(1px + 4%)'],
    ['10px', '90deg'],
    ['90deg', '50%'],
    ['10', '90deg'],
    ['0px', '90deg'],
    ['10px', '2s'],
  ])('%s and %s have nothing between them', (from, to) => {
    expect(mixText(from, to)).toBeNull();
  });

  it('fades a color in from transparent without darkening it', () => {
    const color = mixColors('transparent', 'rgba(200, 100, 0, 1)')(0.5) as { r: number; g: number; b: number; a: number };
    expect([color.r, color.g, color.b, color.a]).toEqual([200, 100, 0, 128]);
  });
});

describe('mixing shadows', () => {
  it('grows a shadow from none', () => {
    expect(mixShadows('none', '0 4px 12px rgba(0, 0, 0, 0.5)', 4)(0.5)).toBe('0px 2px 6px 0px rgba(0, 0, 0, 0.251)');
  });

  it('mixes each shadow and keeps inset', () => {
    expect(mixShadows('inset 0 0 2px red', 'inset 0 0 4px red, inset 0 0 0 2px red', 4)(0.5)).toBe('inset 0 0 3px 0px red, inset 0px 0px 0px 1px rgba(255, 0, 0, 0.502)');
    expect(mixShadows('inset 0 0 2px red', '0 0 2px red', 4)).toBeNull();
  });
});

describe('mixing function lists', () => {
  it.each([
    ['none', 'translateY(-4px) scale(1.1)', 'translatey(-2px) scale(1.05)'],
    ['translateX(10px)', 'translateY(10px)', 'translate(5px, 5px)'],
    ['translateX(10px)', 'translateX(50%)', 'translatex(calc(5px + 25%))'],
    ['scale(1)', 'scale(2, 3)', 'scale(1.5, 2)'],
    ['rotate(0deg)', 'rotate(360deg)', 'rotate(180deg)'],
    ['translateX(10px)', 'scale(2)', 'matrix(1.5, 0, 0, 1.5, 5, 0)'],
  ])('transform %s and %s', (from, to, expected) => {
    expect(mixFunctions(from, to, true)(0.5)).toBe(expected);
  });

  it('turns through a matrix the short way', () => {
    const [a, b] = /matrix\(([^)]+)/
      .exec(mixFunctions('rotate(0deg) scale(1)', 'scale(1) rotate(90deg)', true)(0.5))[1]
      .split(', ')
      .map(Number);
    expect([a, b]).toEqual([0.7071, 0.7071]);
  });

  it.each([
    ['none', 'blur(4px)', 'blur(2px)'],
    ['none', 'brightness(150%)', 'brightness(1.25)'],
    ['grayscale(1)', 'grayscale(0) blur(2px)', 'grayscale(0.5) blur(1px)'],
    ['none', 'drop-shadow(0 2px 4px black)', 'drop-shadow(0px 1px 2px rgba(0, 0, 0, 0.502))'],
  ])('filter %s and %s', (from, to, expected) => {
    expect(mixFunctions(from, to, false)(0.5)).toBe(expected);
  });

  it("doesn't mix unrelated filters", () => {
    expect(mixFunctions('blur(2px)', 'invert(1)', false)).toBeNull();
  });
});
