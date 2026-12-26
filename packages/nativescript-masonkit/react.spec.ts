import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { Div, Form, Input } from '.';
import * as Mason from '.';
import { getMasonKitElements } from './elements';
import { fireEvent } from './forms';

const typings = readFileSync(join(__dirname, 'react/jsx.d.ts'), 'utf8');
const table = /interface MasonIntrinsicElements \{([\s\S]*?)\n\}/.exec(typings)?.[1] ?? '';
const typed = Object.fromEntries([...table.matchAll(/^ {2}(\w+): MasonProps<Mason\.(\w+)>/gm)].map(([, tag, name]) => [tag, name]));

describe('the JSX types', () => {
  it('has every registered tag, with its class', () => {
    const registered = getMasonKitElements();
    expect(Object.keys(typed).sort()).toEqual(registered.map((entry) => entry.tag.toLowerCase()).sort());
    for (const { tag, ctor } of registered) expect((Mason as any)[typed[tag.toLowerCase()]], tag).toBe(ctor);
  });
});

describe('event names as the React renderer passes them', () => {
  it.each(['keyDown', 'focusIn', 'scrollEnd', 'transitionEnd', 'pointerDown'])('%s is the DOM event', (name) => {
    const view = new Div() as any;
    const listener = vi.fn();
    view.addEventListener(name, listener);
    fireEvent(view, name.toLowerCase());
    expect(listener).toHaveBeenCalledTimes(1);
    view.removeEventListener(name, listener);
    fireEvent(view, name.toLowerCase());
    expect(listener).toHaveBeenCalledTimes(1);
  });

  it('leaves NativeScript names alone', () => {
    const view = new Div() as any;
    const listener = vi.fn();
    view.on('layoutChanged', listener);
    expect(view.hasListeners('layoutChanged')).toBe(true);
  });

  it('submits a form through onSubmit', () => {
    const form = new Form() as any;
    const listener = vi.fn();
    form.addEventListener('returnPress', listener);
    form.requestSubmit();
    expect(listener).toHaveBeenCalledTimes(1);
  });

  it('takes autoFocus', () => {
    const input = new Input() as any;
    input.autoFocus = true;
    expect(input.autofocus).toBe(true);
  });
});
