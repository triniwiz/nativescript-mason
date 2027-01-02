/** Where each row of a list starts, from the heights measured so far and an estimate for the rest. */
export class RowOffsets {
  length = 0;
  private _sizes: number[] = [];
  // Fenwick trees over the measured heights and how many there are.
  private _sums = new Float64Array(1);
  private _counts = new Int32Array(1);

  constructor(public estimate: number) {}

  /** Changes the length; heights already measured stay. */
  resize(length: number) {
    if (length === this.length) return;
    this._sizes.length = length;
    this._rebuild();
  }

  splice(at: number, removed: number, added: number) {
    this._sizes.splice(at, removed, ...new Array(added));
    this._rebuild();
  }

  set(index: number, size: number) {
    if (index < 0 || index >= this.length || !Number.isFinite(size)) return;
    size = Math.max(0, size);
    const old = this._sizes[index];
    if (old === size) return;
    this._sizes[index] = size;
    const sum = size - (old ?? 0);
    const count = old === undefined ? 1 : 0;
    for (let i = index + 1; i <= this.length; i += i & -i) {
      this._sums[i] += sum;
      this._counts[i] += count;
    }
  }

  /** The start of the row at `index`; the whole height at `length`. */
  offset(index: number): number {
    const [sum, count] = this._before(index);
    return sum + (index - count) * this.estimate;
  }

  /** The row at `y`, or the nearest. */
  indexAt(y: number): number {
    let index = 0;
    let rest = y;
    for (let step = 1 << (31 - Math.clz32(this.length || 1)); step; step >>= 1) {
      const next = index + step;
      if (next > this.length) continue;
      const size = this._sums[next] + (step - this._counts[next]) * this.estimate;
      if (size <= rest) {
        index = next;
        rest -= size;
      }
    }
    return Math.max(0, Math.min(index, this.length - 1));
  }

  /** Whether every row before `index` has been measured. */
  measuredTo(index: number): boolean {
    return this._before(index)[1] === index;
  }

  /** The mean measured height, or the estimate while there is none. */
  get average(): number {
    const [sum, count] = this._before(this.length);
    return count && sum > 0 ? sum / count : this.estimate;
  }

  private _before(index: number): [number, number] {
    let sum = 0;
    let count = 0;
    for (let i = Math.min(index, this.length); i > 0; i -= i & -i) {
      sum += this._sums[i];
      count += this._counts[i];
    }
    return [sum, count];
  }

  private _rebuild() {
    const n = (this.length = this._sizes.length);
    this._sums = new Float64Array(n + 1);
    this._counts = new Int32Array(n + 1);
    for (let i = 1; i <= n; i++) {
      const size = this._sizes[i - 1];
      if (size !== undefined) {
        this._sums[i] += size;
        this._counts[i]++;
      }
      const up = i + (i & -i);
      if (up <= n) {
        this._sums[up] += this._sums[i];
        this._counts[up] += this._counts[i];
      }
    }
  }
}
