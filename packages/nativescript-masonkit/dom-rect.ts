/** A rectangle in CSS pixels, as `getBoundingClientRect` returns it. */
export class DOMRect {
  constructor(
    public x = 0,
    public y = 0,
    public width = 0,
    public height = 0,
  ) {}

  static fromRect(rect: { x?: number; y?: number; width?: number; height?: number } = {}): DOMRect {
    return new DOMRect(rect.x, rect.y, rect.width, rect.height);
  }

  get left(): number {
    return Math.min(this.x, this.x + this.width);
  }

  get top(): number {
    return Math.min(this.y, this.y + this.height);
  }

  get right(): number {
    return Math.max(this.x, this.x + this.width);
  }

  get bottom(): number {
    return Math.max(this.y, this.y + this.height);
  }

  toJSON() {
    const { x, y, width, height, top, right, bottom, left } = this;
    return { x, y, width, height, top, right, bottom, left };
  }
}

export function unionOf(rects: DOMRect[]): DOMRect {
  if (rects.length === 1) return rects[0];
  // An empty fragment counts only when there is nothing else.
  const filled = rects.filter((r) => r.width || r.height);
  if (!filled.length) return rects[0] ?? new DOMRect();
  const x = Math.min(...filled.map((r) => r.left));
  const y = Math.min(...filled.map((r) => r.top));
  return new DOMRect(x, y, Math.max(...filled.map((r) => r.right)) - x, Math.max(...filled.map((r) => r.bottom)) - y);
}
