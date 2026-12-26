import { beforeEach, describe, expect, it, vi } from 'vitest';

const bridge = vi.hoisted(() => ({ adopt: vi.fn(), release: vi.fn() }));
vi.mock('./foreign-layout', () => ({ adoptForeignLayout: bridge.adopt, releaseForeignLayout: bridge.release }));
const engine = vi.hoisted(() => ({ ReparentChild: vi.fn(), RemoveChild: vi.fn() }));
vi.mock('./panel-helpers', async (importOriginal) => ({ ...(await importOriginal<object>()), masonEngine: () => engine }));
vi.mock('./winui', () => ({ Xaml: {}, XAML_NS: 'Microsoft.UI.Xaml' }));

import { Text } from './text/index.windows';
import { Button } from './button/index.windows';
import { isText_, native_, runMember_ } from './symbols';

function host(cls: any) {
  const view = Object.create(cls.prototype) as any;
  view._children = [];
  view[isText_] = true;
  view[native_] = { IsButton: cls === Button, SetInlineBox: vi.fn(), RemoveInlineBox: vi.fn() };
  Object.defineProperty(view, '_styleHelper', { value: { display: 'block' }, writable: true });
  return view;
}

function plain() {
  return { nativeViewProtected: { id: 'xaml' }, _isMasonChild: false } as any;
}

beforeEach(() => {
  bridge.adopt.mockClear();
  bridge.release.mockClear();
  engine.ReparentChild.mockClear();
  engine.RemoveChild.mockClear();
});

describe.each([
  ['Text', Text],
  ['Button', Button],
])('a plain child of a Windows %s', (_name, cls) => {
  it('is laid out as an inline box and mirrors its CSS layout', () => {
    const parent = host(cls);
    const child = plain();
    expect(parent._addViewToNativeVisualTree(child)).toBe(true);
    expect(parent._view.SetInlineBox).toHaveBeenCalledExactlyOnceWith(child.nativeViewProtected, -1);
    expect(child[runMember_]).toBe('box');
    expect(child._isMasonChild).toBe(true);
    expect(bridge.adopt).toHaveBeenCalledExactlyOnceWith(child);
  });

  it('is unhosted and released on removal', () => {
    const parent = host(cls);
    const child = plain();
    parent._addViewToNativeVisualTree(child);
    parent._removeViewFromNativeVisualTree(child);
    expect(parent._view.RemoveInlineBox).toHaveBeenCalledExactlyOnceWith(child.nativeViewProtected);
    expect(child[runMember_]).toBeUndefined();
    expect(child._isMasonChild).toBe(false);
    expect(bridge.release).toHaveBeenCalledExactlyOnceWith(child);
  });
});

describe.each([
  ['Text', Text],
  ['Button', Button],
])('a Windows %s flex or grid container', (_name, cls) => {
  function container(display: string) {
    const parent = host(cls);
    parent.requestLayout = vi.fn();
    parent._view.ClearRuns = vi.fn();
    parent._view.SetInlineText = vi.fn();
    parent._view.RemoveInlineText = vi.fn();
    parent._styleHelper = { display };
    return parent;
  }

  it.each(['flex', 'grid', 'inline-flex', 'inline-grid', 'grid-lanes', 'inline-grid-lanes'])('hosts a %s child as an item, not an inline box', (display) => {
    const parent = container(display);
    const child = plain();
    parent._children.push(child);
    parent._addViewToNativeVisualTree(child, 0);
    expect(engine.ReparentChild).toHaveBeenCalledExactlyOnceWith(parent._view, child.nativeViewProtected, 0);
    expect(parent._view.SetInlineBox).not.toHaveBeenCalled();
    expect(child[runMember_]).toBeUndefined();

    parent._removeViewFromNativeVisualTree(child);
    expect(engine.RemoveChild).toHaveBeenCalledExactlyOnceWith(parent._view, child.nativeViewProtected);
    expect(child._isMasonChild).toBe(false);
  });

  it('moves hosted children between boxes and items when display changes', () => {
    const parent = container('block');
    const child = plain();
    parent._children.push(child);
    parent._addViewToNativeVisualTree(child, 0);
    expect(child[runMember_]).toBe('box');

    parent._styleHelper = { display: 'flex' };
    parent._windowsFlowTypeChanged();
    expect(parent._view.RemoveInlineBox).toHaveBeenCalledExactlyOnceWith(child.nativeViewProtected);
    expect(engine.ReparentChild).toHaveBeenCalledOnce();
    expect(child[runMember_]).toBeUndefined();

    parent._styleHelper = { display: 'block' };
    parent._windowsFlowTypeChanged();
    expect(engine.RemoveChild).toHaveBeenCalledExactlyOnceWith(parent._view, child.nativeViewProtected);
    expect(parent._view.SetInlineBox).toHaveBeenCalledTimes(2);
    expect(child[runMember_]).toBe('box');
  });
});
