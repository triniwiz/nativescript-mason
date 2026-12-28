import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { Color, unsetValue } from '@nativescript/core';
import { styleUnderTest } from '../../tools/testing/mason-test-kit/style-under-test';
import { style_ } from './symbols';
import { ViewBase } from './common';
import { parseEasing, splitTransition, transitionsLoaded } from './css-transitions';
import { Div, H1, P } from './web';

const weakRef = WeakRef.prototype as any;
weakRef.get ??= function (this: WeakRef<object>) {
  return this.deref();
};

for (const element of [P, H1, Div] as any[]) {
  Object.defineProperty(element.prototype, '_styleHelper', {
    get(this: any) {
      if (!this[style_]) {
        const under = styleUnderTest();
        (under.style as any).view_ = this;
        this[style_] = under.style;
      }
      return this[style_];
    },
  });
}

beforeAll(() => {
  vi.spyOn(ViewBase, 'preflight', 'get').mockReturnValue(false);
});
beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  vi.runAllTimers();
  vi.useRealTimers();
});

// The clock starts on the first frame, 16 ms after the change.
const FRAME = 16;

function make(css: Record<string, string>, element: new () => any = Div) {
  const view = new element();
  view._suspendNativeUpdatesCount = 0;
  const set = (rules: Record<string, unknown>) => view._batchUpdate(() => Object.keys(rules).forEach((name) => (view.style[`css:${name}`] = rules[name])));
  set(css);
  view._isLoaded = true;
  transitionsLoaded(view.style);
  vi.advanceTimersByTime(FRAME);
  const shown: any = view._styleHelper;
  const events: string[] = [];
  for (const name of ['transitionrun', 'transitionstart', 'transitionend', 'transitioncancel']) view.on(name, (event: any) => events.push(`${name.slice(10)} ${event.propertyName} ${Math.round(event.elapsedTime * 100) / 100}`));
  return { view, set, shown, events };
}

const wait = (ms: number) => vi.advanceTimersByTime(ms);

describe('the transition shorthand', () => {
  it.each([
    ['opacity 1s', ['opacity', '1s', 'ease', '0s']],
    ['all 200ms ease-in 50ms', ['all', '200ms', 'ease-in', '50ms']],
    ['1s', ['all', '1s', 'ease', '0s']],
    ['none', ['none', '0s', 'ease', '0s']],
    ['width 1s cubic-bezier(0.1, 0.2, 0.3, 1), color .5s linear 1s', ['width, color', '1s, .5s', 'cubic-bezier(0.1, 0.2, 0.3, 1), linear', '0s, 1s']],
  ])('%s', (value, expected) => {
    expect(splitTransition(value)).toEqual(expected);
  });

  it('drops an entry it cannot read', () => {
    expect(splitTransition('opacity width 1s')).toBeUndefined();
    expect(make({ transition: 'opacity width 1s' }).view.style.transitionDuration).toBeUndefined();
  });
});

describe('timing functions', () => {
  it.each([
    ['linear', 0.3, 0.3],
    ['steps(4)', 0.3, 0.25],
    ['steps(4, start)', 0.3, 0.5],
    ['steps(2, jump-none)', 0.6, 1],
    ['steps(2, jump-both)', 0.1, 1 / 3],
    ['step-end', 0.99, 0],
    ['step-start', 0.01, 1],
    ['linear(0, 0.8 25%, 1)', 0.25, 0.8],
    ['linear(0, 1, 0)', 0.5, 1],
    ['cubic-bezier(0, 0, 1, 1)', 0.4, 0.4],
  ])('%s at %s', (text, t, expected) => {
    expect(parseEasing(text)(t)).toBeCloseTo(expected, 4);
  });

  it.each([
    'cubic-bezier(2, 0, 1, 1)',
    'cubic-bezier(, 0, 1, 1)',
    'cubic-bezier(0, , 1, 1)',
    'cubic-bezier( , , , )',
    'steps(0)',
    'steps(1, jump-none)',
    'steps(2.5)',
    'steps(2px)',
    'steps(2, bogus)',
    'steps(2, )',
    'steps(2, start, end)',
    'wobble',
    'linear(0)',
    'linear(0, 0.5 foo%, 1)',
    'linear(0, 0.5 %, 1)',
    'linear(0, 0.5 50px%, 1)',
    'linear(0, 0.5 Infinity%, 1)',
    'linear(0, , 1)',
    'linear(0, 0.5 10% 20% 30%, 1)',
  ])('%s is not valid', (text) => {
    expect(parseEasing(text)).toBeUndefined();
  });

  it('every curve ends where it should', () => {
    for (const text of ['ease', 'steps(3)', 'steps(3, start)', 'steps(3, jump-none)', 'steps(3, jump-both)', 'linear(0, 0.2, 1)']) expect(parseEasing(text)(1)).toBeCloseTo(1, 6);
  });
});

describe('a view with a transition', () => {
  it('moves a number over the duration', () => {
    const { set, shown, view, events } = make({ transition: 'flex-grow 1s linear', 'flex-grow': '0' });
    set({ 'flex-grow': '10' });
    expect(view.style.flexGrow).toBe(10);
    expect(shown.flexGrow).toBe(0);
    wait(FRAME + 496);
    expect(shown.flexGrow).toBeCloseTo(4.96, 1);
    wait(600);
    expect(shown.flexGrow).toBe(10);
    expect(events).toEqual(['run flex-grow 0', 'start flex-grow 0', 'end flex-grow 1']);
    expect(vi.getTimerCount()).toBe(0);
  });

  it.each([
    ['width', '100px', '200px', 'width', (value: any) => value.value],
    ['padding-left', '100px', '200px', 'paddingLeft', (value: any) => value.value],
    ['margin-top', '100px', '200px', 'marginTop', (value: any) => value.value],
    ['font-size', '100px', '200px', 'fontSize', (value: any) => value.value ?? value],
    ['letter-spacing', '100px', '200px', 'letterSpacing', (value: any) => value.value ?? value],
    ['row-gap', '100px', '200px', 'rowGap', (value: any) => value.value],
    ['top', '100px', '200px', 'top', (value: any) => value.value],
    ['max-width', '100px', '200px', 'maxWidth', (value: any) => value.value],
  ])('%s', (name, from, to, key, read) => {
    const { set, shown } = make({ transition: 'all 1s linear', [name]: from });
    const start = read(shown[key]);
    set({ [name]: to });
    expect(read(shown[key])).toBeCloseTo(start, 1);
    wait(FRAME + 496);
    expect(read(shown[key]) / start).toBeCloseTo(1.496, 1);
    wait(600);
    expect(read(shown[key]) / start).toBeCloseTo(2, 3);
  });

  it('keeps a unitless line height one', () => {
    const { set, shown } = make({ transition: 'all 1s linear', 'line-height': '1' }, P);
    const write = vi.spyOn(shown, 'lineHeight', 'set');
    set({ 'line-height': '2' });
    wait(FRAME + 496);
    expect(Number(write.mock.lastCall[0])).toBeCloseTo(1.496, 1);
    wait(600);
    expect(write.mock.lastCall[0]).toBe('2');
  });

  it('mixes colors', () => {
    const { set, shown } = make({ transition: 'color 1s linear', color: '#000000' });
    set({ color: '#ffffff' });
    wait(FRAME + 496);
    expect(new Color(shown.color).r).toBeGreaterThan(110);
    expect(new Color(shown.color).r).toBeLessThan(140);
  });

  it('takes the inheriting children along', () => {
    const { set, shown, view } = make({ transition: 'color 1s linear', color: '#000000' });
    const child: any = make({}, Div).view;
    const own: any = make({ color: '#ff0000' }, Div).view;
    for (const each of [child, own]) each.parent = view;
    vi.spyOn(view, 'eachChild').mockImplementation(((visit: any) => [child, own].forEach(visit)) as never);
    set({ color: '#ffffff' });
    wait(FRAME + 496);
    expect(child._styleHelper.color).toBe(shown.color);
    expect(new Color(own._styleHelper.color).g).toBe(0);
    wait(600);
    expect(child._styleHelper.color >>> 0).toBe(0xffffffff);
  });

  it('turns back in the time it had taken', () => {
    const { set, shown, events } = make({ transition: 'flex-grow 1s linear', 'flex-grow': '0' });
    set({ 'flex-grow': '10' });
    wait(FRAME + 240);
    set({ 'flex-grow': '0' });
    expect(shown.flexGrow).toBeCloseTo(2.4, 1);
    wait(FRAME + 260);
    expect(shown.flexGrow).toBe(0);
    expect(events).toEqual(['run flex-grow 0', 'start flex-grow 0', 'cancel flex-grow 0.24', 'run flex-grow 0', 'start flex-grow 0', 'end flex-grow 0.24']);
  });

  it('starts a new target from where it is', () => {
    const { set, shown } = make({ transition: 'flex-grow 1s linear', 'flex-grow': '0' });
    set({ 'flex-grow': '10' });
    wait(FRAME + 496);
    set({ 'flex-grow': '20' });
    expect(shown.flexGrow).toBeCloseTo(4.96, 1);
    wait(FRAME + 496);
    expect(shown.flexGrow).toBeCloseTo(12.4, 0);
  });

  it('waits for the delay', () => {
    const { set, shown, events } = make({ transition: 'flex-grow 1s linear 500ms', 'flex-grow': '0' });
    set({ 'flex-grow': '10' });
    wait(400);
    expect(shown.flexGrow).toBe(0);
    expect(events).toEqual(['run flex-grow 0']);
    wait(FRAME + 640);
    expect(shown.flexGrow).toBeGreaterThan(4);
  });

  it('goes back to the element own style when no rule sets it any more', () => {
    const { set, shown, view } = make({ transition: 'all 1s linear' });
    const before = Array.from(shown.u8View);
    set({ 'flex-grow': '10', 'padding-left': '40px' });
    wait(1100);
    set({ 'flex-grow': unsetValue, 'padding-left': unsetValue });
    expect(shown.flexGrow).toBe(10);
    wait(100);
    set({ 'flex-grow': unsetValue });
    wait(400);
    expect(shown.flexGrow).toBeCloseTo(5, 0);
    wait(600);
    expect(Array.from(shown.u8View)).toEqual(before);
    expect(view.style.flexGrow).toBe(0);
  });

  it('leaves other properties and views alone', () => {
    const { set, shown } = make({ transition: 'opacity 1s', 'flex-grow': '0' });
    set({ 'flex-grow': '10' });
    expect(shown.flexGrow).toBe(10);
    const plain = make({ 'flex-grow': '0' });
    plain.set({ 'flex-grow': '10' });
    expect(plain.shown.flexGrow).toBe(10);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('gives each property the timing written for it', () => {
    const { view, set, shown } = make({ transition: 'all 1s linear, padding 2s linear, flex-grow 0s', 'padding-left': '0px', 'margin-left': '0px', 'flex-grow': '0' });
    set({ 'padding-left': '100px', 'margin-left': '100px', 'flex-grow': '4' });
    expect(shown.flexGrow).toBe(4);
    wait(FRAME + 496);
    expect(shown.marginLeft.value / shown.paddingLeft.value).toBeCloseTo(2, 3);
    expect(view.style.transition).toBe('all 1s linear 0s, padding 2s linear 0s, flex-grow 0s ease 0s');
  });

  it('changes at once what has no value in between', () => {
    const { set, shown } = make({ transition: 'all 1s', width: '10px' });
    set({ width: 'auto' });
    expect(shown.width).toBe('auto');
    expect(vi.getTimerCount()).toBe(0);
  });

  it('plays a transform to none', () => {
    const { set, view, events } = make({ transition: 'transform 1s linear' });
    const write = vi.spyOn(view._styleHelper, 'transform', 'set');
    set({ transform: 'scale(0.5)' });
    wait(1100);
    set({ transform: unsetValue });
    wait(FRAME + 496);
    expect(write.mock.lastCall[0]).toMatch(/^scale\(0\.7/);
    wait(600);
    expect(write.mock.lastCall[0] || 'none').toBe('none');
    expect(events.filter((event) => event.startsWith('end')).length).toBe(2);
  });

  it('plays a shorthand set on the style', () => {
    const { view, shown } = make({ transition: 'all 1s linear' });
    view.style.padding = '10px 20px';
    wait(1100);
    const start = shown.paddingLeft.value;
    view.style.padding = '10px 40px';
    wait(FRAME + 496);
    expect(shown.paddingLeft.value / start).toBeCloseTo(1.496, 1);
    expect(shown.paddingTop.value / start).toBeCloseTo(0.5, 3);
    wait(600);
    expect(shown.paddingLeft.value / start).toBeCloseTo(2, 3);
  });

  it('shows the end when it leaves the page', () => {
    const { set, shown, view, events } = make({ transition: 'flex-grow 1s linear', 'flex-grow': '0' });
    set({ 'flex-grow': '10' });
    wait(200);
    view.onUnloaded();
    expect(shown.flexGrow).toBe(10);
    expect(events.at(-1)).toMatch(/^cancel/);
    wait(100);
    expect(vi.getTimerCount()).toBe(0);
  });
});
