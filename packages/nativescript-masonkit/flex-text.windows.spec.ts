import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('./foreign-layout', () => ({ adoptForeignLayout: vi.fn(), releaseForeignLayout: vi.fn() }));
const engine = vi.hoisted(() => {
  const parents = new Map<any, any>();
  const engine = {
    detach(child: any) {
      const panel = parents.get(child);
      if (panel) panel.items = panel.items.filter((c: any) => c !== child);
      parents.delete(child);
    },
    ReparentChild(panel: any, child: any, index: number) {
      if (parents.get(child) === panel) return;
      engine.detach(child);
      panel.items.splice(index < 0 || index > panel.items.length ? panel.items.length : index, 0, child);
      parents.set(child, panel);
    },
    RemoveChild(panel: any, child: any) {
      if (parents.get(child) === panel) engine.detach(child);
    },
  };
  return engine;
});
vi.mock('./panel-helpers', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  masonEngine: () => engine,
  removeNativeChild: (panel: any, child: any) => engine.RemoveChild(panel, child.nativeViewProtected),
}));
vi.mock('./winui', () => ({ Xaml: {}, XAML_NS: 'Microsoft.UI.Xaml' }));

import { View } from '@nativescript/core';
import { Text } from './text/index.windows';
import { Button } from './button/index.windows';
import { isMasonView_, isPlaceholder_, isText_, native_ } from './symbols';

class FakeTextNode {
  Data = '';
  isBreak = false;
  SetBreak(value: boolean) {
    this.isBreak = value;
  }
}

class FakeText {
  Children = {};
  items: any[] = [];
  members: any[] = [];
  font = '';
  IsButton = false;

  private put(item: any, index: number) {
    this.drop(item);
    this.members.splice(index < 0 || index > this.members.length ? this.members.length : index, 0, item);
  }
  private drop(item: any) {
    this.members = this.members.filter((m) => m !== item);
  }
  SetRun(run: any, index: number) {
    this.put(run, index);
  }
  RemoveRun(run: any) {
    this.drop(run);
  }
  SetInlineText(text: any, index: number) {
    this.put(text, index);
  }
  RemoveInlineText(text: any) {
    this.drop(text);
  }
  SetInlineBox(box: any, index: number) {
    engine.detach(box);
    this.put(box, index);
  }
  RemoveInlineBox(box: any) {
    this.drop(box);
  }
  ClearRuns() {
    this.members = [];
  }
  SetFontFamily(value: string) {
    this.font = value;
  }
}

(globalThis as any).NativeScript = { Mason: { Text: FakeText, TextNode: FakeTextNode } };

function host(cls: any, display: string) {
  const view = Object.create(cls.prototype) as any;
  view._children = [];
  view[isText_] = true;
  view[native_] = new FakeText();
  view.requestLayout = vi.fn();
  const style = { display, copyTextStyleTo: vi.fn() };
  Object.defineProperty(view, '_styleHelper', { value: style });
  return view;
}

function element(id: string, display = 'block', text = false) {
  const view = { id, IsButton: false };
  const child = Object.create(View.prototype);
  const fields = {
    [isMasonView_]: true,
    [isText_]: text,
    _view: view,
    nativeViewProtected: view,
    _isMasonChild: false,
    _styleHelper: { display, position: 'static', float: 'none', hasBoxStyle: false },
  };
  for (const key of Reflect.ownKeys(fields)) Object.defineProperty(child, key, { value: fields[key], writable: true });
  return child;
}

function add(parent: any, child: any, at = parent._children.length) {
  parent._children.splice(at, 0, child);
  parent._addViewToNativeVisualTree(child, -1);
  return child;
}

function remove(parent: any, child: any) {
  const index = parent._children.indexOf(child);
  parent._children.splice(index, 1);
  parent._removeViewFromNativeVisualTree(child);
  parent._windowsMergeAt(index);
}

function text(parent: any, data: string, index = -1) {
  const node = { data };
  parent._updateTextNode(node, { type: index < 0 ? 'add' : 'insert', index });
  return node;
}

function setDisplay(parent: any, display: string) {
  parent._styleHelper.display = display;
  parent._windowsFlowTypeChanged();
}

const name = (item: any) => item.id ?? (item.isBreak ? 'br' : item.Data);
const items = (parent: any) => parent._view.items.map((i: any) => (i instanceof FakeText ? `[${i.members.map(name).join('|')}]` : i.id));
const runs = (parent: any) => parent._view.members.map(name);

beforeEach(() => vi.clearAllMocks());

describe.each([
  ['Text', Text],
  ['Button', Button],
])('a flex %s on Windows', (_name, cls) => {
  it('lays loose text out as an item beside its elements', () => {
    const parent = host(cls, 'flex');
    add(parent, element('icon'));
    text(parent, 'Save');
    expect(items(parent)).toEqual(['icon', '[Save]']);
    expect(runs(parent)).toEqual([]);
  });

  it('itemizes text that was there before the first element', () => {
    const parent = host(cls, 'grid');
    text(parent, 'Save');
    expect(runs(parent)).toEqual(['Save']);
    add(parent, element('icon'), 0);
    expect(items(parent)).toEqual(['icon', '[Save]']);
    expect(runs(parent)).toEqual([]);
  });

  it('keeps text alone as its own text', () => {
    const parent = host(cls, 'flex');
    text(parent, 'Save');
    expect(items(parent)).toEqual([]);
    expect(runs(parent)).toEqual(['Save']);
  });

  it('follows display changes both ways', () => {
    const parent = host(cls, 'inline-block');
    text(parent, 'a');
    const span = add(parent, element('span', 'inline', true));
    text(parent, 'b');
    expect(runs(parent)).toEqual(['a', 'span', 'b']);

    setDisplay(parent, 'inline-flex');
    expect(items(parent)).toEqual(['[a]', 'span', '[b]']);
    expect(runs(parent)).toEqual([]);
    expect(span._styleHelper.display).toBe('block');

    setDisplay(parent, 'inline-block');
    expect(items(parent)).toEqual([]);
    expect(runs(parent)).toEqual(['a', 'span', 'b']);
    expect(span._styleHelper.display).toBe('inline');
  });

  it('splits and merges loose text around an element', () => {
    const parent = host(cls, 'flex');
    add(parent, element('one'));
    text(parent, 'a');
    text(parent, 'b');
    expect(items(parent)).toEqual(['one', '[a|b]']);
    const two = add(parent, element('two'), 2);
    expect(items(parent)).toEqual(['one', '[a]', 'two', '[b]']);
    remove(parent, two);
    expect(items(parent)).toEqual(['one', '[a|b]']);
  });

  it('drops the box of removed text', () => {
    const parent = host(cls, 'flex');
    add(parent, element('icon'));
    const label = text(parent, 'Save');
    parent._masonRemoveChild(label);
    expect(items(parent)).toEqual(['icon']);
  });

  it('keeps breaks in order through display changes', () => {
    const parent = host(cls, 'block');
    text(parent, 'a');
    const view = { id: 'br-box' };
    const br = { [isPlaceholder_]: true, [native_]: view, _view: view } as any;
    parent._children.push(br);
    parent._windowsAttachPlaceholder(br, -1);
    add(parent, element('icon'));
    expect(runs(parent)).toEqual(['a', 'br', 'icon']);
    setDisplay(parent, 'flex');
    expect(items(parent)).toEqual(['[a]', 'br-box', 'icon']);
    setDisplay(parent, 'block');
    expect(items(parent)).toEqual([]);
    expect(runs(parent)).toEqual(['a', 'br', 'icon']);
  });

  it('goes back to plain text once its content is replaced', () => {
    const parent = host(cls, 'flex');
    parent._removeView = (child: any) => parent._removeViewFromNativeVisualTree(child);
    add(parent, element('icon'));
    text(parent, 'Save');
    parent._masonRemoveChildren();
    expect(items(parent)).toEqual([]);
    text(parent, 'Saved');
    expect(runs(parent)).toEqual(['Saved']);
  });
});
