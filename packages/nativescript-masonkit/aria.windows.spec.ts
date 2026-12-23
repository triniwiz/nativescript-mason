import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ImageBase, ViewBase } from './common';
import { native_ } from './symbols';
import { A, H2, Header, Nav, Section } from './web';

const calls: Array<[string, string]> = [];
const engine: Record<string, any> = {
  AddEventListener: vi.fn(() => 1),
  SetTabIndex: vi.fn(),
  SetAria: vi.fn((_el: any, name: string, value: string) => calls.push([name, value])),
};

(globalThis as any).NativeScript = { Mason: { Mason: { Instance: () => engine }, EventListener: class {} } };
(globalThis as any).NSWinRT = { asDelegate: (_name: string, fn: any) => fn };

/** Gives the element a native view as initNativeView does, and returns what it was told. */
function attach(view: any): Array<[string, string]> {
  view[native_] = {};
  calls.length = 0;
  view.initNativeView();
  return calls.splice(0);
}

const set = (view: any, values: Record<string, unknown>) => {
  calls.length = 0;
  Object.assign(view, values);
  return calls.splice(0);
};

beforeEach(() => (calls.length = 0));

describe('role and aria-*', () => {
  it('reads and writes under both names', () => {
    const view = new ViewBase() as any;
    expect(view.ariaLabel).toBeNull();
    view['aria-label'] = ' Close ';
    view.ariaExpanded = true;
    expect([view.ariaLabel, view['aria-expanded']]).toEqual(['Close', 'true']);
    view.ariaLabel = null;
    expect(view['aria-label']).toBeNull();
  });

  it('waits for the native view, then follows changes', () => {
    const view = new ViewBase() as any;
    expect(set(view, { role: 'button', ariaPressed: false })).toEqual([]);
    expect(attach(view)).toEqual([
      ['role', 'button'],
      ['aria-pressed', 'false'],
    ]);
    expect(set(view, { ariaPressed: 'mixed' })).toEqual([['aria-pressed', 'mixed']]);
    expect(set(view, { ariaPressed: undefined })).toEqual([['aria-pressed', '']]);
  });

  it('tells a plain element nothing', () => {
    expect(attach(new ViewBase())).toEqual([]);
  });

  it('gives a range the limits ARIA assumes', () => {
    const view = new ViewBase() as any;
    attach(view);
    expect(set(view, { role: 'slider', ariaValueMax: 5 })).toEqual([
      ['role', 'slider'],
      ['aria-valuemin', '0'],
      ['aria-valuemax', '100'],
      ['aria-level', ''],
      ['aria-valuemax', '5'],
    ]);
  });

  it('knows what tags are', () => {
    const heading = new H2() as any;
    expect(attach(heading)).toEqual([
      ['role', 'heading'],
      ['aria-level', '2'],
    ]);
    expect(set(heading, { role: 'tab' })).toContainEqual(['aria-level', '']);
    expect(set(heading, { role: null })).toEqual(
      expect.arrayContaining([
        ['role', 'heading'],
        ['aria-level', '2'],
      ]),
    );
    expect(attach(new Nav())).toEqual([['role', 'navigation']]);
  });

  it('makes a header a banner only outside a section, and a section a region once named', () => {
    const section = new Section() as any;
    expect(attach(section)).toEqual([]);
    expect(set(section, { ariaLabel: 'News' })).toEqual([
      ['aria-label', 'News'],
      ['role', 'region'],
    ]);
    expect(attach(new Header())).toEqual([['role', 'banner']]);
    const inner = new Header() as any;
    Object.defineProperty(inner, 'parent', { value: section });
    expect(attach(inner)).toEqual([]);
  });

  it('makes a link one while it goes somewhere', () => {
    const link = new A() as any;
    expect(attach(link)).toEqual([]);
    expect(set(link, { href: '#x' })).toEqual([['role', 'link']]);
    expect(set(link, { href: '' })).toEqual([['role', '']]);
  });

  it('names an image by its alt text', () => {
    const image = new ImageBase() as any;
    image.alt = 'A cat';
    expect(attach(image)).toEqual([
      ['role', 'img'],
      ['aria-label', 'A cat'],
    ]);
    expect(set(image, { alt: '' })).toEqual([
      ['aria-label', ''],
      ['role', 'none'],
    ]);
  });
});
