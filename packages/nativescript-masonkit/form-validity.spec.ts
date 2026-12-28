import { describe, expect, it } from 'vitest';
import { stepOf, toNumber, validityOf } from './form-validity';

const failing = (control: any, custom = '') => {
  const { valid, ...flags } = validityOf(control, custom);
  const names = Object.entries(flags)
    .filter(([, on]) => on)
    .map(([name]) => name);
  expect(valid).toBe(!names.length);
  return names;
};

describe('constraint validation', () => {
  it.each([
    [{ type: 'text', value: '', required: true }, ['valueMissing']],
    [{ type: 'text', value: '' }, []],
    [{ type: 'checkbox', value: 'on', required: true, checked: false }, ['valueMissing']],
    [{ type: 'checkbox', value: 'on', required: true, checked: true }, []],
    [{ type: 'range', value: '', required: true }, []],
    [{ type: 'email', value: 'nope' }, ['typeMismatch']],
    [{ type: 'email', value: 'a@b.co' }, []],
    [{ type: 'email', value: 'a@b.co, c@d.co', multiple: true }, []],
    [{ type: 'url', value: 'example.com' }, ['typeMismatch']],
    [{ type: 'url', value: 'https://example.com' }, []],
    [{ type: 'text', value: 'abc', pattern: '[a-z]{2}' }, ['patternMismatch']],
    [{ type: 'text', value: '', pattern: '[a-z]{2}' }, []],
    [{ type: 'text', value: 'abc', pattern: '(' }, []],
    [{ type: 'text', value: 'abc', minLength: 5, maxLength: -1, defaultValue: '' }, ['tooShort']],
    [{ type: 'text', value: 'abc', minLength: 5, maxLength: -1, defaultValue: 'abc' }, []],
    [{ type: 'number', value: '5', min: '6', max: '', step: '' }, ['rangeUnderflow']],
    [{ type: 'number', value: '9', min: '', max: '8', step: '' }, ['rangeOverflow']],
    [{ type: 'number', value: '1.5', min: '', max: '', step: '' }, ['stepMismatch']],
    [{ type: 'number', value: '1.5', min: '', max: '', step: 'any' }, []],
    [{ type: 'number', value: '0.3', min: '0', max: '', step: '0.1' }, []],
    [{ type: 'number', value: '5', min: '1', max: '', step: '2' }, []],
    [{ type: 'number', value: 'x', min: '', max: '', step: '' }, ['badInput']],
    [{ type: 'date', value: '2024-02-01', min: '2024-02-02', max: '', step: '' }, ['rangeUnderflow']],
    [{ type: 'date', value: '2024-02-08', min: '2024-02-01', max: '', step: '7' }, []],
    [{ type: 'time', value: '10:30:15', min: '', max: '', step: '' }, ['stepMismatch']],
    [{ type: 'week', value: '2024-W05', min: '', max: '2024-W04', step: '' }, ['rangeOverflow']],
  ])('%j fails %j', (control, expected) => {
    expect(failing(control)).toEqual(expected);
  });

  it('adds a custom message to the rest', () => {
    expect(failing({ type: 'text', value: '' }, 'Taken')).toEqual(['customError']);
  });

  it('reads values the way each type orders them', () => {
    expect(toNumber('month', '1970-03')).toBe(2);
    expect(toNumber('time', '01:00')).toBe(3600000);
    expect(toNumber('week', '1970-W01')).toBe(-3 * 86400000);
    expect(toNumber('date', '2024-2-1')).toBeNaN();
    expect(stepOf('time', '')).toBe(60000);
    expect(stepOf('number', '-1')).toBe(1);
  });

  it('rejects impossible calendar dates, invalid ISO weeks, and non-finite steps', () => {
    expect(toNumber('date', '2024-02-29')).not.toBeNaN();
    expect(toNumber('date', '2023-02-29')).toBeNaN();
    expect(toNumber('date', '2024-02-31')).toBeNaN();
    expect(toNumber('date', '2024-04-31')).toBeNaN();
    expect(toNumber('datetime-local', '2024-02-31T12:00')).toBeNaN();
    expect(toNumber('datetime-local', '2024-01-15T24:00')).toBeNaN();
    expect(toNumber('datetime-local', '2024-02-29T12:00')).not.toBeNaN();
    expect(failing({ type: 'date', value: '2024-02-31' })).toEqual(['badInput']);

    expect(toNumber('week', '2020-W53')).not.toBeNaN();
    expect(toNumber('week', '2015-W53')).not.toBeNaN();
    expect(toNumber('week', '2021-W53')).toBeNaN();
    expect(toNumber('week', '2024-W53')).toBeNaN();
    expect(toNumber('week', '2024-W00')).toBeNaN();
    expect(toNumber('week', '2024-W54')).toBeNaN();
    expect(toNumber('week', '0000-W01')).toBeNaN();
    expect(failing({ type: 'week', value: '2024-W53' })).toEqual(['badInput']);

    expect(stepOf('number', Infinity)).toBe(1);
    expect(stepOf('number', 'Infinity')).toBe(1);
    expect(stepOf('number', '-Infinity')).toBe(1);
    expect(stepOf('number', NaN)).toBe(1);
    expect(stepOf('date', 1e308)).toBe(86400000);
  });
});
