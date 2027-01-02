/** A 4x4 matrix by columns, as in `matrix3d()`. */
export type Matrix3d = number[];

const IDENTITY: Matrix3d = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const dot = (a: number[], b: number[]) => a.reduce((sum, value, i) => sum + value * b[i], 0);
const scaled = (a: number[], by: number) => a.map((value) => value * by);
const less = (a: number[], b: number[], by: number) => a.map((value, i) => value - b[i] * by);

export function multiply(a: Matrix3d, b: Matrix3d): Matrix3d {
  return IDENTITY.map((_, i) => [0, 1, 2, 3].reduce((sum, k) => sum + a[k * 4 + (i % 4)] * b[(i >> 2) * 4 + k], 0));
}

export const translation = (x: number, y: number, z: number): Matrix3d => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
export const scaling = (x: number, y: number, z: number): Matrix3d => [x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0, 0, 0, 0, 1];
export const perspective = (distance: number): Matrix3d => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, -1 / Math.max(distance, 1), 0, 0, 0, 1];

export function rotation(x: number, y: number, z: number, angle: number): Matrix3d {
  const size = Math.hypot(x, y, z);
  if (!size) return IDENTITY;
  const half = Math.sin(angle / 2) / size;
  return ofQuaternion([x * half, y * half, z * half, Math.cos(angle / 2)]);
}

function ofQuaternion([x, y, z, w]: number[]): Matrix3d {
  return [1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w), 0, 2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w), 0, 2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y), 0, 0, 0, 0, 1];
}

interface Parts {
  translate: number[];
  scale: number[];
  /** xy, xz, yz. */
  skew: number[];
  /** The bottom row once the rest is taken out. */
  perspective: number[];
  quaternion: number[];
}

/** CSS Transforms 2, "Decomposing a 3D matrix"; null when it is flat or can't be taken apart. */
function decompose(m: Matrix3d): Parts | null {
  if (!m[15]) return null;
  m = scaled(m, 1 / m[15]);
  const translate = m.slice(12, 15);
  const rows = [0, 1, 2].map((column) => m.slice(column * 4, column * 4 + 3));
  const cross = (a: number[], b: number[]) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const determinant = dot(rows[0], cross(rows[1], rows[2]));
  if (Math.abs(determinant) < 1e-9) return null;
  const bottom = [m[3], m[7], m[11]];
  // What the rest of the matrix takes to its bottom row.
  const inverse = [cross(rows[1], rows[2]), cross(rows[2], rows[0]), cross(rows[0], rows[1])];
  const persp = [0, 1, 2].map((i) => (bottom[0] * inverse[0][i] + bottom[1] * inverse[1][i] + bottom[2] * inverse[2][i]) / determinant);

  let [x, y, z] = rows;
  const scale = [Math.hypot(...x), 0, 0];
  x = scaled(x, 1 / scale[0]);
  const skew = [dot(x, y), 0, 0];
  y = less(y, x, skew[0]);
  scale[1] = Math.hypot(...y);
  y = scaled(y, 1 / scale[1]);
  skew[0] /= scale[1];
  skew[1] = dot(x, z);
  z = less(z, x, skew[1]);
  skew[2] = dot(y, z);
  z = less(z, y, skew[2]);
  scale[2] = Math.hypot(...z);
  z = scaled(z, 1 / scale[2]);
  skew[1] /= scale[2];
  skew[2] /= scale[2];
  if (dot(x, cross(y, z)) < 0) {
    for (let i = 0; i < 3; i++) scale[i] *= -1;
    [x, y, z] = [x, y, z].map((row) => scaled(row, -1));
  }
  const q = [1 + x[0] - y[1] - z[2], 1 - x[0] + y[1] - z[2], 1 - x[0] - y[1] + z[2], 1 + x[0] + y[1] + z[2]].map((v) => Math.sqrt(Math.max(v, 0)) / 2);
  if (z[1] > y[2]) q[0] = -q[0];
  if (x[2] > z[0]) q[1] = -q[1];
  if (y[0] > x[1]) q[2] = -q[2];
  return { translate, scale, skew, perspective: [...persp, 1 - dot(persp, translate)], quaternion: q };
}

function compose({ translate, scale, skew, perspective: p, quaternion }: Parts): Matrix3d {
  const bottom: Matrix3d = [1, 0, 0, p[0], 0, 1, 0, p[1], 0, 0, 1, p[2], 0, 0, 0, p[3]];
  let m = multiply(translation(translate[0], translate[1], translate[2]), ofQuaternion(quaternion));
  m = multiply(m, [1, 0, 0, 0, skew[0], 1, 0, 0, skew[1], skew[2], 1, 0, 0, 0, 0, 1]);
  m = multiply(m, scaling(scale[0], scale[1], scale[2]));
  return multiply(bottom, m);
}

function slerp(a: number[], b: number[], t: number): number[] {
  const product = Math.min(1, Math.max(-1, dot(a, b)));
  if (Math.abs(product) === 1) return a;
  const angle = Math.acos(product);
  const w = Math.sin(t * angle) / Math.sin(angle);
  return a.map((value, i) => value * (Math.cos(t * angle) - product * w) + b[i] * w);
}

/** The matrices between two, or null when a browser jumps from one to the other too. */
export function mixMatrix3d(from: Matrix3d, to: Matrix3d): ((t: number) => Matrix3d) | null {
  const a = decompose(from);
  const b = decompose(to);
  if (!a || !b) return null;
  const mix = (key: 'translate' | 'scale' | 'skew' | 'perspective', t: number) => a[key].map((value, i) => lerp(value, b[key][i], t));
  return (t) => compose({ translate: mix('translate', t), scale: mix('scale', t), skew: mix('skew', t), perspective: mix('perspective', t), quaternion: slerp(a.quaternion, b.quaternion, t) });
}
