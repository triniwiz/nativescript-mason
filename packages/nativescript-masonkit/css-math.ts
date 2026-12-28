/**
 * `calc()`, `min()`, `max()` and `clamp()` evaluated with Mason's units. Lengths resolve to CSS px
 * as read; a pure `%` result stays a percentage. A sum of `%` and a length is kept as both parts
 * for layout to resolve, and so is a `min()`/`max()` across them, which only mason-core can hold.
 */

/** `n<unit>` in CSS px, a percentage (e.g. `em` on `font-size`), or undefined if unresolvable. */
export type CssUnitResolver = (n: number, unit: string) => number | { percent: number } | undefined;

export type CssMathResult = { kind: 'length'; px: number } | { kind: 'percent'; percent: number } | { kind: 'number'; value: number };

/** A length plus a percentage, e.g. `calc(50% - 8px)`, resolved against the containing block during layout. */
export type CssMathMixed = { kind: 'mixed'; px: number; percent: number };

/** Well formed, but it compares a percentage with a length: `min(100%, 600px)`. */
export type CssMathDeferred = { kind: 'deferred' };

/** A length (px), a percentage (pct) or both, or a plain number. */
interface Value {
  number: boolean;
  px: number;
  pct: number;
}

const MATH_FUNCTION = /^(calc|min|max|clamp)\(/i;
const MATH_FUNCTION_ANYWHERE = /(?<![\w-])(calc|min|max|clamp)\(/i;
const URL = /(?<![\w-])url\(/i;
const STRING = /"(?:[^"\\]|\\[^])*(?:"|$)|'(?:[^'\\]|\\[^])*(?:'|$)/;

/** Whether `value` is a single math function, e.g. `calc(1rem + 2px)`. */
export function isCssMathFunction(value: string): boolean {
  return MATH_FUNCTION.test(value.trim());
}

/** Whether `value` holds a math function anywhere. */
export function hasCssMathFunction(value: string): boolean {
  return MATH_FUNCTION_ANYWHERE.test(value);
}

type Token = { type: 'number'; value: number; unit: string } | { type: 'op'; op: string } | { type: 'open'; fn: string } | { type: 'close' } | { type: 'comma' };

const NUMBER = /^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?/i;
const UNIT = /^(%|[a-z]+)/i;
const IDENT = /^[a-z-]+/i;

function tokenize(source: string): Token[] | undefined {
  const tokens: Token[] = [];
  let i = 0;
  while (i < source.length) {
    const ch = source[i];
    if (/\s/.test(ch)) {
      i++;
      continue;
    }
    const rest = source.slice(i);
    const previous = tokens[tokens.length - 1];
    // A sign belongs to the number unless it follows an operand.
    const signAllowed = !previous || previous.type === 'op' || previous.type === 'open' || previous.type === 'comma';
    const number = (signAllowed || (ch !== '+' && ch !== '-')) && NUMBER.exec(rest);
    if (number) {
      i += number[0].length;
      const unit = UNIT.exec(source.slice(i));
      if (unit) {
        i += unit[0].length;
      }
      tokens.push({ type: 'number', value: parseFloat(number[0]), unit: unit ? unit[0].toLowerCase() : '' });
      continue;
    }
    if (ch === '+' || ch === '-' || ch === '*' || ch === '/') {
      tokens.push({ type: 'op', op: ch });
      i++;
      continue;
    }
    if (ch === '(') {
      tokens.push({ type: 'open', fn: '' });
      i++;
      continue;
    }
    if (ch === ')') {
      tokens.push({ type: 'close' });
      i++;
      continue;
    }
    if (ch === ',') {
      tokens.push({ type: 'comma' });
      i++;
      continue;
    }
    const ident = IDENT.exec(rest);
    if (ident && source[i + ident[0].length] === '(') {
      tokens.push({ type: 'open', fn: ident[0].toLowerCase() });
      i += ident[0].length + 1;
      continue;
    }
    return undefined;
  }
  return tokens;
}

class Parser {
  private at = 0;
  /** Set when a comparison has to wait for layout. */
  deferred = false;

  constructor(
    private readonly tokens: Token[],
    private readonly resolveUnit: CssUnitResolver,
  ) {}

  done(): boolean {
    return this.at === this.tokens.length;
  }

  private peek(): Token | undefined {
    return this.tokens[this.at];
  }

  private next(): Token | undefined {
    return this.tokens[this.at++];
  }

  sum(): Value | undefined {
    let left = this.product();
    while (left) {
      const token = this.peek();
      if (token?.type !== 'op' || (token.op !== '+' && token.op !== '-')) {
        break;
      }
      this.next();
      const right = this.product();
      if (!right || right.number !== left.number) {
        return undefined;
      }
      const sign = token.op === '+' ? 1 : -1;
      left = { number: left.number, px: left.px + sign * right.px, pct: left.pct + sign * right.pct };
    }
    return left;
  }

  private product(): Value | undefined {
    let left = this.operand();
    while (left) {
      const token = this.peek();
      if (token?.type !== 'op' || (token.op !== '*' && token.op !== '/')) {
        break;
      }
      this.next();
      const right = this.operand();
      if (!right) {
        return undefined;
      }
      if (token.op === '*') {
        // One side has to be a plain number.
        if (left.number) {
          left = { number: right.number, px: right.px * left.px, pct: right.pct * left.px };
        } else if (right.number) {
          left = { number: false, px: left.px * right.px, pct: left.pct * right.px };
        } else {
          return undefined;
        }
      } else {
        // Only by a number; dividing by zero gives an infinity the caller rejects.
        if (!right.number) {
          return undefined;
        }
        left = { number: left.number, px: left.px / right.px, pct: left.pct / right.px };
      }
    }
    return left;
  }

  private operand(): Value | undefined {
    const token = this.next();
    if (!token) {
      return undefined;
    }
    if (token.type === 'number') {
      if (token.unit === '') {
        return { number: true, px: token.value, pct: 0 };
      }
      const resolved = this.resolveUnit(token.value, token.unit);
      if (resolved === undefined) {
        return token.unit === '%' ? { number: false, px: 0, pct: token.value } : undefined;
      }
      return typeof resolved === 'number' ? { number: false, px: resolved, pct: 0 } : { number: false, px: 0, pct: resolved.percent };
    }
    if (token.type === 'open') {
      return this.call(token.fn);
    }
    return undefined;
  }

  private call(fn: string): Value | undefined {
    const args: Value[] = [];
    for (;;) {
      const arg = this.sum();
      if (!arg) {
        return undefined;
      }
      args.push(arg);
      const token = this.next();
      if (token?.type === 'close') {
        break;
      }
      if (token?.type !== 'comma') {
        return undefined;
      }
    }
    switch (fn) {
      case '':
      case 'calc':
        return args.length === 1 ? args[0] : undefined;
      case 'min':
        return this.compare(args, Math.min);
      case 'max':
        return this.compare(args, Math.max);
      case 'clamp': {
        if (args.length !== 3) {
          return undefined;
        }
        const [min, preferred, max] = args;
        const upper = this.compare([preferred, max], Math.min);
        return upper && this.compare([min, upper], Math.max);
      }
      default:
        return undefined;
    }
  }

  /** min()/max() over values of one kind. */
  private compare(args: Value[], pick: (...values: number[]) => number): Value | undefined {
    const [first] = args;
    if (args.some((arg) => arg.number !== first.number || !Number.isFinite(arg.px) || !Number.isFinite(arg.pct))) {
      return undefined;
    }
    if (first.number) {
      return { number: true, px: pick(...args.map((arg) => arg.px)), pct: 0 };
    }
    if (args.every((arg) => arg.pct === 0)) {
      return { number: false, px: pick(...args.map((arg) => arg.px)), pct: 0 };
    }
    if (args.every((arg) => arg.px === 0)) {
      return { number: false, px: 0, pct: pick(...args.map((arg) => arg.pct)) };
    }
    this.deferred = true;
    return { number: false, px: 0, pct: 0 };
  }
}

/**
 * Evaluate one math function, e.g. `clamp(1rem, 2.5vw, 2rem)`, or undefined
 * when it isn't one, doesn't parse, or mixes `%` with a length.
 */
export function evaluateCssMath(value: string, resolveUnit: CssUnitResolver): CssMathResult | undefined {
  const result = evaluate(value, resolveUnit);
  return result?.kind === 'mixed' || result?.kind === 'deferred' ? undefined : result;
}

/** As {@link evaluateCssMath}, but a sum of `%` and a length is kept as both parts, and a comparison of them is reported. */
export function evaluateCssMathMixed(value: string, resolveUnit: CssUnitResolver): CssMathResult | CssMathMixed | CssMathDeferred | undefined {
  return evaluate(value, resolveUnit);
}

function evaluate(value: string, resolveUnit: CssUnitResolver): CssMathResult | CssMathMixed | CssMathDeferred | undefined {
  const source = value.trim();
  if (!MATH_FUNCTION.test(source)) {
    return undefined;
  }
  const tokens = tokenize(source);
  if (!tokens) {
    return undefined;
  }
  const parser = new Parser(tokens, resolveUnit);
  const result = parser.sum();
  if (!result || !parser.done()) {
    return undefined;
  }
  if (!Number.isFinite(result.px) || !Number.isFinite(result.pct)) {
    return undefined;
  }
  if (parser.deferred) {
    return { kind: 'deferred' };
  }
  if (result.number) {
    return { kind: 'number', value: result.px };
  }
  if (result.pct !== 0 && result.px !== 0) {
    return { kind: 'mixed', px: result.px, percent: result.pct };
  }
  if (result.pct !== 0) {
    return { kind: 'percent', percent: result.pct };
  }
  return { kind: 'length', px: result.px };
}

function round(n: number): number {
  return Math.round(n * 10000) / 10000;
}

/** A result as CSS text: `12px`, `50%` or `1.5`. */
export function cssMathText(result: CssMathResult): string {
  switch (result.kind) {
    case 'length':
      return `${round(result.px)}px`;
    case 'percent':
      return `${round(result.percent)}%`;
    case 'number':
      return `${round(result.value)}`;
  }
}

/**
 * Replace every math function in `value` that resolves with its result, leaving the rest as is:
 * `0 0 calc(0.5rem + 1px) red` becomes `0 0 9px red`.
 */
export function substituteCssMath(value: string, resolveUnit: CssUnitResolver): string {
  if (!hasCssMathFunction(value)) {
    return value;
  }
  const pattern = new RegExp(`${STRING.source}|${URL.source}|${MATH_FUNCTION_ANYWHERE.source}`, 'gi');
  let out = '';
  let last = 0;
  let match: RegExpExecArray | null;
  while ((match = pattern.exec(value))) {
    if (match[0][0] === '"' || match[0][0] === "'") {
      continue;
    }
    const open = match.index + match[0].length - 1;
    const close = closingParen(value, open);
    if (close === -1) {
      break;
    }
    pattern.lastIndex = close + 1;
    // A url() is opaque: a data: URL may contain anything.
    if (/^url\(/i.test(match[0])) {
      continue;
    }
    const result = evaluateCssMath(value.slice(match.index, close + 1), resolveUnit);
    if (result) {
      out += value.slice(last, match.index) + cssMathText(result);
      last = close + 1;
    }
  }
  return out + value.slice(last);
}

function closingParen(value: string, open: number): number {
  let depth = 0;
  for (let i = open; i < value.length; i++) {
    const ch = value[i];
    if (ch === '"' || ch === "'") {
      for (i++; i < value.length; i++) {
        if (value[i] === '\\') i++;
        else if (value[i] === ch) break;
      }
    } else if (ch === '(') {
      depth++;
    } else if (ch === ')' && --depth === 0) {
      return i;
    }
  }
  return -1;
}
