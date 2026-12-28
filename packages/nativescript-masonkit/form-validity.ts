export interface ValidityState {
  readonly valid: boolean;
  readonly valueMissing: boolean;
  readonly typeMismatch: boolean;
  readonly patternMismatch: boolean;
  readonly tooLong: boolean;
  readonly tooShort: boolean;
  readonly rangeUnderflow: boolean;
  readonly rangeOverflow: boolean;
  readonly stepMismatch: boolean;
  readonly badInput: boolean;
  readonly customError: boolean;
}

export const NO_ERRORS: ValidityState = Object.freeze({
  valid: true,
  valueMissing: false,
  typeMismatch: false,
  patternMismatch: false,
  tooLong: false,
  tooShort: false,
  rangeUnderflow: false,
  rangeOverflow: false,
  stepMismatch: false,
  badInput: false,
  customError: false,
});

// The patterns the HTML standard gives.
const EMAIL = /^[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$/;
const ABSOLUTE_URL = /^[a-zA-Z][a-zA-Z0-9+.-]*:\S+$/;

const TEXT_LIKE = new Set(['text', 'search', 'url', 'tel', 'email', 'password']);
const RANGED = new Set(['number', 'range', 'date', 'time', 'datetime-local', 'month', 'week']);

const DAY = 86400000;
/** Default step of each type, in the unit `toNumber` returns, and what one step counts. */
const STEPS: Record<string, [number, number]> = {
  number: [1, 1],
  range: [1, 1],
  date: [1, DAY],
  week: [1, 7 * DAY],
  month: [1, 1],
  time: [60, 1000],
  'datetime-local': [60, 1000],
};

function parseUtcDate(iso: string, year: number, month: number, day: number): number {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return NaN;
  const d = new Date(ms);
  return d.getUTCFullYear() === year && d.getUTCMonth() === month - 1 && d.getUTCDate() === day ? ms : NaN;
}

function isoWeek1Start(year: number): number {
  const d = new Date(0);
  d.setUTCFullYear(year, 0, 4);
  d.setUTCHours(0, 0, 0, 0);
  return d.getTime() - ((d.getUTCDay() + 6) % 7) * DAY;
}

/** A value as a number that orders and steps like the type does; NaN when it isn't one. */
export function toNumber(type: string, value: unknown): number {
  const text = value == null ? '' : String(value).trim();
  if (!text) return NaN;
  let m: RegExpExecArray | null;
  switch (type) {
    case 'number':
    case 'range':
      return /^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(text) ? Number(text) : NaN;
    case 'date':
      m = /^(\d{4,})-(\d\d)-(\d\d)$/.exec(text);
      return m ? parseUtcDate(`${text}T00:00:00Z`, +m[1], +m[2], +m[3]) : NaN;
    case 'month':
      m = /^(\d{4,})-(\d\d)$/.exec(text);
      return m && +m[2] >= 1 && +m[2] <= 12 ? (+m[1] - 1970) * 12 + +m[2] - 1 : NaN;
    case 'week': {
      m = /^(\d{4,})-W(\d\d)$/.exec(text);
      if (!m) return NaN;
      const year = +m[1];
      const week = +m[2];
      if (year < 1 || week < 1) return NaN;
      const start = isoWeek1Start(year);
      const weeks = (isoWeek1Start(year + 1) - start) / (7 * DAY);
      return week <= weeks ? start + (week - 1) * 7 * DAY : NaN;
    }
    case 'time':
      m = /^([01]\d|2[0-3]):([0-5]\d)(?::([0-5]\d(?:\.\d{1,3})?))?$/.exec(text);
      return m ? ((+m[1] * 60 + +m[2]) * 60 + +(m[3] ?? 0)) * 1000 : NaN;
    case 'datetime-local':
      m = /^(\d{4,})-(\d\d)-(\d\d)[T ]\d\d:\d\d(?::\d\d(?:\.\d{1,3})?)?$/.exec(text);
      return m ? parseUtcDate(`${text.replace(' ', 'T')}Z`, +m[1], +m[2], +m[3]) : NaN;
  }
  return NaN;
}

/** The size of a step, or 0 when any value goes. */
export function stepOf(type: string, step: unknown): number {
  const [standard, unit] = STEPS[type] ?? [1, 1];
  if (typeof step === 'string' && step.trim().toLowerCase() === 'any') return 0;
  const value = Number(step);
  const raw = step !== '' && step != null && Number.isFinite(value) && value > 0 ? value * unit : NaN;
  return Number.isFinite(raw) ? raw : standard * unit;
}

function offStep(control: any, value: number): boolean {
  const { type } = control;
  const step = stepOf(type, control.step);
  if (!step) return false;
  const min = toNumber(type, control.min);
  // ISO weeks start on Mondays; the epoch was a Thursday.
  const base = !Number.isNaN(min) ? min : type === 'week' ? -3 * DAY : toNumber(type, control.defaultValue) || 0;
  const steps = (value - base) / step;
  return Math.abs(steps - Math.round(steps)) > 1e-7 * Math.max(1, Math.abs(steps));
}

function matchesPattern(pattern: string, value: string): boolean {
  let regex: RegExp;
  try {
    regex = new RegExp(`^(?:${pattern})$`, 'u');
  } catch {
    return true;
  }
  return regex.test(value);
}

function isMissing(control: any, value: string): boolean {
  if (!control.required) return false;
  if (control.type === 'checkbox') return !control.checked;
  if (control.type === 'radio') return !control._groupChecked();
  return !['range', 'color', 'button', 'submit', 'reset'].includes(control.type) && value === '';
}

export function validityOf(control: any, custom: string): ValidityState {
  const { type } = control;
  const value: string = control.value ?? '';
  const errors: any = { customError: !!custom, valueMissing: isMissing(control, value) };
  if (value !== '') {
    const text = TEXT_LIKE.has(type);
    if (type === 'email') {
      const list = control.multiple ? value.split(',').map((v) => v.trim()) : [value.trim()];
      errors.typeMismatch = !list.every((v) => EMAIL.test(v));
    } else if (type === 'url') errors.typeMismatch = !ABSOLUTE_URL.test(value.trim());
    if (text && control.pattern) errors.patternMismatch = !matchesPattern(control.pattern, value);
    if (text || type === undefined || type === 'textarea') {
      // Only what the user typed is too long or too short.
      const edited = value !== control.defaultValue;
      errors.tooLong = edited && control.maxLength >= 0 && value.length > control.maxLength;
      errors.tooShort = edited && control.minLength >= 0 && value.length < control.minLength;
    }
    if (RANGED.has(type)) {
      const number = toNumber(type, value);
      if (Number.isNaN(number)) errors.badInput = true;
      else {
        errors.rangeUnderflow = number < toNumber(type, control.min);
        errors.rangeOverflow = number > toNumber(type, control.max);
        errors.stepMismatch = offStep(control, number);
      }
    }
  }
  if (!Object.values(errors).some(Boolean)) return NO_ERRORS;
  return Object.freeze({ ...NO_ERRORS, ...errors, valid: false });
}

export function validationMessageOf(control: any, validity: ValidityState, custom: string): string {
  if (validity.valid) return '';
  if (custom) return custom;
  if (validity.valueMissing) {
    if (control.type === 'checkbox') return 'Please check this box if you want to proceed.';
    if (control.type === 'radio') return 'Please select one of these options.';
    if (control.options) return 'Please select an item in the list.';
    return control.type === 'file' ? 'Please select a file.' : 'Please fill out this field.';
  }
  if (validity.typeMismatch) return control.type === 'email' ? 'Please enter an email address.' : 'Please enter a URL.';
  if (validity.patternMismatch) return 'Please match the requested format.';
  if (validity.tooLong) return `Please shorten this text to ${control.maxLength} characters or less.`;
  if (validity.tooShort) return `Please lengthen this text to ${control.minLength} characters or more.`;
  if (validity.badInput) return 'Please enter a valid value.';
  const numeric = control.type === 'number' || control.type === 'range';
  if (validity.rangeUnderflow) return `Value must be ${control.min} or ${numeric ? 'more' : 'later'}.`;
  if (validity.rangeOverflow) return `Value must be ${control.max} or ${numeric ? 'less' : 'earlier'}.`;
  return 'Please enter a valid value.';
}
