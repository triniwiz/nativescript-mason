import { beforeEach, describe, expect, it, vi } from 'vitest';

const bridge = vi.hoisted(() => ({ adopt: vi.fn(), release: vi.fn() }));
vi.mock('./foreign-layout', () => ({ adoptForeignLayout: bridge.adopt, releaseForeignLayout: bridge.release }));

const engine = vi.hoisted(() => ({
  content: new Map<any, any[]>(),
  log: [] as string[],
  of(parent: any): any[] {
    if (!this.content.has(parent)) this.content.set(parent, []);
    return this.content.get(parent);
  },
  InsertContent(parent: any, item: any, index: number) {
    for (const items of this.content.values()) if (items.includes(item)) items.splice(items.indexOf(item), 1);
    const items = this.of(parent);
    items.splice(index < 0 || index > items.length ? items.length : index, 0, item);
    this.log.push('insert');
  },
  RemoveContent(parent: any, item: any) {
    const items = this.of(parent);
    if (items.includes(item)) items.splice(items.indexOf(item), 1);
    this.log.push('remove');
  },
  ClearContent(parent: any) {
    this.of(parent).length = 0;
  },
  FlushContent() {
    this.log.push('flush');
  },
  SetContentFont: vi.fn(),
}));
vi.mock('./panel-helpers', async (importOriginal) => ({ ...(await importOriginal<object>()), masonEngine: () => engine }));
vi.mock('./winui', () => ({ Xaml: {}, XAML_NS: 'Microsoft.UI.Xaml' }));

import { Button } from './button/index.windows';
import { fontInternalProperty } from '@nativescript/core/ui/styling/style-properties';
import { Li } from './li/index.windows';
import { queueContentFlush } from './style';
import { isPlaceholder_, isText_, native_ } from './symbols';
import { Scroll } from './scroll/index.windows';
import { Text } from './text/index.windows';
import { View } from './view/index.windows';

class FakeTextNode {
  Data = '';
  isBreak = false;
  SetBreak(value: boolean) {
    this.isBreak = value;
  }
}
(globalThis as any).NativeScript = { Mason: { TextNode: FakeTextNode } };

function host(cls: any) {
  const view = Object.create(cls.prototype) as any;
  view._children = [];
  view[isText_] = cls === Text || cls === Button;
  view[native_] = {};
  view.requestLayout = vi.fn();
  view._removeView = (child: any) => view._removeViewFromNativeVisualTree(child);
  return view;
}

const element = (id: string) => ({ nativeViewProtected: { id }, _isMasonChild: false }) as any;

function add(parent: any, child: any, at = parent._children.length, attach = true) {
  parent._children.splice(at, 0, child);
  if (attach) parent._addViewToNativeVisualTree(child, -1);
  return child;
}

function text(parent: any, data: string, index = -1) {
  const node = { data };
  parent._updateTextNode(node, { type: index < 0 ? 'add' : 'insert', index });
  return node;
}

function lineBreak() {
  const view = { id: 'br' };
  return { [isPlaceholder_]: true, [native_]: view, _view: view } as any;
}

const content = (parent: any) => engine.of(parent._view).map((item) => item.id ?? item.Data);

beforeEach(() => {
  vi.clearAllMocks();
  engine.content.clear();
  engine.log = [];
});

describe.each([
  ['View', View],
  ['Scroll', Scroll],
  ['Li', Li],
  ['Text', Text],
  ['Button', Button],
])('children of a Windows %s', (_name, cls) => {
  it('go over in author order however they attach', () => {
    const parent = host(cls);
    const late = add(parent, element('late'), 0, false);
    text(parent, 'a');
    add(parent, element('b'));
    text(parent, 'c');
    expect(content(parent)).toEqual(['a', 'b', 'c']);
    parent._addViewToNativeVisualTree(late, -1);
    expect(content(parent)).toEqual(['late', 'a', 'b', 'c']);
    text(parent, 'x', 2);
    expect(content(parent)).toEqual(['late', 'a', 'x', 'b', 'c']);
  });

  it('keep breaks in order', () => {
    const parent = host(cls);
    text(parent, 'a');
    text(parent, 'b');
    const br = lineBreak();
    parent._masonInsertChild(br, 1);
    expect(content(parent)).toEqual(['a', 'br', 'b']);
    parent._masonRemoveChild(br);
    expect(content(parent)).toEqual(['a', 'b']);
  });

  it('mirror a plain child and release it on removal', () => {
    const parent = host(cls);
    const child = add(parent, element('plain'));
    expect(child._isMasonChild).toBe(true);
    expect(bridge.adopt).toHaveBeenCalledExactlyOnceWith(child);
    parent._removeViewFromNativeVisualTree(child);
    expect(content(parent)).toEqual([]);
    expect(child._isMasonChild).toBe(false);
    expect(bridge.release).toHaveBeenCalledExactlyOnceWith(child);
  });

  it('are replaced and removed in place', () => {
    const parent = host(cls);
    const first = text(parent, 'a');
    text(parent, 'b');
    parent._updateTextNode({ data: 'c' }, { type: 'replace', index: 1 });
    expect(content(parent)).toEqual(['a', 'c']);
    parent._masonRemoveChild(first);
    expect(content(parent)).toEqual(['c']);
    parent._masonRemoveChildren();
    expect(content(parent)).toEqual([]);
    expect(parent._children).toEqual([]);
  });

  it('are applied once per turn', async () => {
    const parent = host(cls);
    text(parent, 'a');
    add(parent, element('b'));
    expect(engine.log).toEqual(['insert', 'insert']);
    await Promise.resolve();
    expect(engine.log).toEqual(['insert', 'insert', 'flush']);
  });
});

it('a child without a native view is left to its host', () => {
  const parent = host(View);
  expect(parent._addViewToNativeVisualTree({}, 0)).toBe(false);
  expect(engine.log).toEqual([]);
});

it('a container hands its font to the text directly inside it', () => {
  const parent = host(View);
  parent[fontInternalProperty.setNative]({ fontFamily: 'Consolas' });
  expect(engine.SetContentFont).toHaveBeenCalledExactlyOnceWith(parent._view, expect.any(String));
});

it('queued flushes collapse into one', async () => {
  queueContentFlush();
  queueContentFlush();
  await Promise.resolve();
  expect(engine.log).toEqual(['flush']);
});
