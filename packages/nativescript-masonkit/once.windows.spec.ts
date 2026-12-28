import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent } from './forms';
import { Input } from './input';
import { native_ } from './symbols';
import { Div } from './web';

const listeners = new Map<number, (event: any) => void>();
let nextId = 1;
const engine = {
  AddEventListener: (_el: any, _type: string, fn: (event: any) => void) => {
    listeners.set(nextId, fn);
    return nextId++;
  },
  RemoveEventListener: (_el: any, _type: string, id: number) => listeners.delete(id),
};
(globalThis as any).NativeScript = { Mason: { Mason: { Instance: () => engine }, EventListener: class {} } };
(globalThis as any).NSWinRT = { asDelegate: (_name: string, fn: any) => fn };

function div(): any {
  const view = new Div() as any;
  view[native_] = {};
  Object.defineProperty(view, '_view', { value: view[native_], configurable: true });
  return view;
}

const click = () => [...listeners.values()].forEach((fn) => fn({ Type: 'click' }));

beforeEach(() => listeners.clear());

describe('listeners that run once', () => {
  it.each([
    ['once()', (view: any, fn: any) => view.once('click', fn)],
    ['{ once: true }', (view: any, fn: any) => view.addEventListener('click', fn, { once: true })],
  ])('%s hears one native event, then lets go', (_name, listen) => {
    const view = div();
    const fn = vi.fn();
    listen(view, fn);
    click();
    click();
    expect(fn).toHaveBeenCalledTimes(1);
    expect(listeners.size).toBe(0);
    expect(view.hasListeners('click')).toBeFalsy();
  });

  it('also when code fires the event', () => {
    const view = div();
    const fn = vi.fn();
    view.once('click', fn);
    fireEvent(view, 'click');
    click();
    expect(fn).toHaveBeenCalledTimes(1);
  });

  it('can be removed before it runs', () => {
    const view = div();
    const fn = vi.fn();
    view.once('click', fn);
    view.off('click', fn);
    click();
    expect(fn).not.toHaveBeenCalled();
    expect(listeners.size).toBe(0);
  });

  it('removes { once: true } via removeEventListener without options and does not bind options as this', () => {
    const view = div();
    const fn = vi.fn();
    view.addEventListener('click', fn, { once: true });
    view.removeEventListener('click', fn);
    click();
    expect(fn).not.toHaveBeenCalled();
    expect(listeners.size).toBe(0);
    expect(view.hasListeners('click')).toBeFalsy();

    const seen: unknown[] = [];
    view.addEventListener(
      'click',
      function (this: unknown) {
        seen.push(this);
      },
      { once: true },
    );
    click();
    expect(seen).toEqual([view]);

    const captureFn = vi.fn(function (this: unknown) {
      seen.push(this);
    });
    view.addEventListener('click', captureFn, { capture: true });
    click();
    expect(seen[1]).toBe(view);
    view.removeEventListener('click', captureFn, true);
    click();
    expect(captureFn).toHaveBeenCalledTimes(1);
    expect(listeners.size).toBe(0);
  });

  it.each([
    ['with a key it does not know', { once: true, other: 1 }],
    [
      'made by a class',
      new (class Options {
        once = true;
      })(),
    ],
    ['with an inherited flag', Object.create({ once: true })],
  ])('takes options %s', (_name, options) => {
    const view = div();
    const seen: unknown[] = [];
    view.addEventListener(
      'click',
      function (this: unknown) {
        seen.push(this);
      },
      options,
    );
    click();
    click();
    expect(seen).toEqual([view]);
  });

  it('calls with an Observable or a plain object as this', () => {
    const view = div();
    for (const target of [new Div(), {}, { name: 'x' }]) {
      const seen: unknown[] = [];
      const fn = function (this: unknown) {
        seen.push(this);
      };
      view.addEventListener('click', fn, target);
      click();
      click();
      expect(seen).toHaveLength(2);
      expect(seen[0]).toBe(target);
      view.removeEventListener('click', fn, target);
      expect(listeners.size).toBe(0);
    }
  });

  it('works for textChange, which stands on input', () => {
    const input = new Input() as any;
    const fn = vi.fn();
    input.once('textChange', fn);
    input.notify({ eventName: 'input', object: input });
    input.notify({ eventName: 'input', object: input });
    expect(fn).toHaveBeenCalledTimes(1);
    input.on('textChange', fn);
    input.notify({ eventName: 'input', object: input });
    expect(fn).toHaveBeenCalledTimes(2);
  });
});
