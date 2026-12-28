import { describe, expect, it } from 'vitest';
import { callsOf, matrix3dOf, mixFunctions } from './css-interpolate';

// A quarter and three fifths of the way, as Chrome has them.
const MIXES: [string, string, number[], number[]][] = [
  ['none', 'rotateY(180deg)', [0.70711, 0, -0.70711, 0, 0, 1, 0, 0, 0.70711, 0, 0.70711, 0, 0, 0, 0, 1], [-0.30902, 0, -0.95106, 0, 0, 1, 0, 0, 0.95106, 0, -0.30902, 0, 0, 0, 0, 1]],
  ['rotateY(0deg)', 'rotateX(90deg)', [1, 0, 0, 0, 0, 0.92388, 0.38268, 0, 0, -0.38268, 0.92388, 0, 0, 0, 0, 1], [1, 0, 0, 0, 0, 0.58779, 0.80902, 0, 0, -0.80902, 0.58779, 0, 0, 0, 0, 1]],
  ['rotate3d(1,1,0,30deg)', 'rotate3d(0,1,1,80deg)', [0.83434, 0.3018, -0.4613, 0, -0.15433, 0.93124, 0.33013, 0, 0.52921, -0.20424, 0.82354, 0, 0, 0, 0, 1], [0.57864, 0.55786, -0.59495, 0, -0.44659, 0.82712, 0.34121, 0, 0.68245, 0.06826, 0.72774, 0, 0, 0, 0, 1]],
  ['none', 'rotate3d(1,1,0,90deg)', [0.96194, 0.03806, -0.2706, 0, 0.03806, 0.96194, 0.2706, 0, 0.2706, -0.2706, 0.92388, 0, 0, 0, 0, 1], [0.79389, 0.20611, -0.57206, 0, 0.20611, 0.79389, 0.57206, 0, 0.57206, -0.57206, 0.58779, 0, 0, 0, 0, 1]],
  ['perspective(400px) rotateY(20deg)', 'perspective(800px) rotateY(100deg)', [0.76604, 0, -0.64279, 0.00141, 0, 1, 0, 0, 0.64279, 0, 0.76604, -0.00168, 0, 0, 0, 1], [0.37461, 0, -0.92718, 0.00162, 0, 1, 0, 0, 0.92718, 0, 0.37461, -0.00066, 0, 0, 0, 1]],
  ['none', 'perspective(200px) translateZ(20px)', [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, -0.00125, 0, 0, 5, 0.99375], [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, -0.003, 0, 0, 12, 0.964]],
  ['perspective(300px) translateZ(10px)', 'rotateX(40deg) translate(20px,5px)', [1.02586, 0, 0, 0, 0, 1.01028, 0.17814, -0.00045, 0, -0.17814, 1.01028, -0.00253, 5, 0.95756, 8.56211, 1.00446], [1.01379, 0, 0, 0, 0, 0.92615, 0.41235, -0.00055, 0, -0.41235, 0.92615, -0.00123, 12, 2.29813, 6.06629, 1.0057]],
  ['translate3d(10px,0,30px) scale(2)', 'rotate3d(1,2,3,200deg)', [1.36982, -0.84342, 0.68901, 0, 0.9604, 1.45756, -0.12517, 0, -0.29345, 0.27206, 0.91644, 0, 7.5, 0, 22.5, 1], [-0.03589, -0.89544, 1.07559, 0, 1.33725, 0.29547, 0.2906, 0, -0.29491, 0.73917, 0.60553, 0, 4, 0, 12, 1]],
  ['matrix3d(1,0,0,0.001,0,1,0,0,0,0,1,-0.002,10,20,30,1)', 'rotateY(40deg)', [0.98481, 0, -0.17365, 0.001, 0, 1, 0, 0, 0.17365, 0, 0.98481, -0.00135, 7.5, 15, 22.5, 1.00938], [0.91355, 0, -0.40674, 0.00069, 0, 1, 0, 0, 0.40674, 0, 0.91355, -0.00057, 4, 8, 12, 1.012]],
  ['skewX(30deg) rotateX(20deg)', 'scale3d(1,2,3)', [1, 0, 0, 0, 0.50862, 1.20741, 0.32352, 0, -0.22215, -0.38823, 1.44889, 0, 0, 0, 0, 1], [1, 0, 0, 0, 0.34722, 1.58443, 0.22268, 0, -0.17377, -0.30618, 2.17859, 0, 0, 0, 0, 1]],
];

describe('mixing 3D transforms', () => {
  it.each(MIXES)('%s to %s', (from, to, quarter, later) => {
    const mix = mixFunctions(from, to, true);
    for (const [t, expected] of [
      [0.25, quarter],
      [0.6, later],
    ] as [number, number[]][]) {
      const actual = matrix3dOf(callsOf(mix(t)));
      actual.forEach((value, i) => expect(Math.abs(value - expected[i]), `${mix(t)} at ${i}`).toBeLessThan(i > 11 ? 0.05 : 0.0005));
    }
  });

  it('treats a zero rotation axis as identity and preserves t=0 and t=1 endpoints', () => {
    const identity = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
    expect(matrix3dOf(callsOf('rotate3d(0, 0, 0, 45deg)'))).toEqual(identity);
    const mix = mixFunctions('none', 'rotateY(90deg)', true);
    expect(matrix3dOf(callsOf(mix(0)))).toEqual(identity);
    const end = matrix3dOf(callsOf(mix(1)));
    const expectedEnd = matrix3dOf(callsOf('rotateY(90deg)'));
    end.forEach((value, i) => expect(Math.abs(value - expectedEnd[i])).toBeLessThan(0.0005));
  });
});
