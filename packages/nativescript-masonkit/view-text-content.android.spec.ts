import { describe, expect, it, vi } from 'vitest';
import { Scroll } from './scroll';
import { native_ } from './symbols';
import { Tree } from './tree';
import { View } from './view';
import { Div } from './web';

(Tree as any)._tree = { native: {} };

describe.each([
  ['div', Div],
  ['view', View],
  ['scroll', Scroll],
])('%s textContent', (_tag, Element) => {
  function withContainerNative() {
    const created: Array<{ data: string; setData: ReturnType<typeof vi.fn> }> = [];
    const origOrg = (globalThis as any).org;
    class FakeTextNode {
      data: string;
      setData = vi.fn((v: string) => {
        this.data = v;
      });
      constructor(_mason: unknown, text: string) {
        this.data = text;
        created.push(this);
      }
    }
    (globalThis as any).org = {
      nativescript: {
        mason: {
          masonkit: {
            TextNode: FakeTextNode,
            Mason: {
              getShared: () => ({ setDeviceScale: () => {}, setViewportListener: () => {} }),
              ViewportListener: class {},
            },
          },
        },
      },
    };
    const element = new Element() as any;
    const addChildAt = vi.fn();
    const removeChild = vi.fn();
    const removeChildAt = vi.fn();
    const requestLayout = vi.fn();
    element[native_] = { addChildAt, removeChild, removeChildAt };
    element.requestLayout = requestLayout;
    const load = () => element._resumeNativeUpdates(element._suspendNativeUpdatesCount);
    const cleanup = () => {
      (globalThis as any).org = origOrg;
    };
    return { element, created, addChildAt, removeChild, removeChildAt, requestLayout, load, cleanup };
  }

  it('mounts a native TextNode and updates it in place without recreating it', () => {
    const { element, created, addChildAt, load, cleanup } = withContainerNative();
    try {
      load();
      element.textContent = 'January';
      expect(created).toHaveLength(1);
      expect(created[0].data).toBe('January');
      expect(addChildAt).toHaveBeenCalledTimes(1);
      expect(addChildAt).toHaveBeenCalledWith(created[0], 0);

      element.textContent = 'February';
      expect(created).toHaveLength(1);
      expect(created[0].setData).toHaveBeenCalledWith('February');
      expect(addChildAt).toHaveBeenCalledTimes(1);
      expect(element.textContent).toBe('February');
    } finally {
      cleanup();
    }
  });

  it('clears the native text run on empty, null, or undefined and re-adds on later writes', () => {
    const { element, created, addChildAt, removeChild, load, cleanup } = withContainerNative();
    try {
      load();
      element.textContent = 'Hello';
      expect(created).toHaveLength(1);

      element.textContent = null;
      expect(removeChild).toHaveBeenCalledWith(created[0]);
      expect(element._children).toHaveLength(0);
      expect(element.textContent).toBe('');

      element.textContent = 'Again';
      expect(created).toHaveLength(2);
      expect(created[1].data).toBe('Again');
      expect(addChildAt).toHaveBeenCalledTimes(2);
    } finally {
      cleanup();
    }
  });

  it('applies textContent set before native updates resume', () => {
    const { element, created, addChildAt, load, cleanup } = withContainerNative();
    try {
      element.textContent = 42;
      expect(created).toHaveLength(0);
      load();
      expect(created).toHaveLength(1);
      expect(created[0].data).toBe('42');
      expect(addChildAt).toHaveBeenCalledWith(created[0], 0);
    } finally {
      cleanup();
    }
  });
});
