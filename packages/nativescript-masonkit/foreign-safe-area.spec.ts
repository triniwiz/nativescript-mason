import { describe, expect, it } from 'vitest';
import { withRootSafeArea } from './foreign-layout';

const zero = { left: 0, top: 0, right: 0, bottom: 0 };

describe('foreign child safe area', () => {
  it('ignores insets that its root no longer has', () => {
    const view: any = { getSafeAreaInsets: () => ({ left: 186, top: 0, right: 0, bottom: 0 }) };
    let seen;
    withRootSafeArea(view, zero, () => (seen = view.getSafeAreaInsets()));
    expect(seen).toEqual(zero);
    expect(view.getSafeAreaInsets().left).toBe(186);
  });

  it('keeps the insets under a root that covers the whole screen', () => {
    const insets = { left: 0, top: 186, right: 0, bottom: 0 };
    const view: any = { getSafeAreaInsets: () => insets };
    let seen;
    withRootSafeArea(view, { left: 0, top: 186, right: 0, bottom: 102 }, () => (seen = view.getSafeAreaInsets()));
    expect(seen).toEqual(insets);
  });

  it('restores an inherited method, also after an error', () => {
    const view = Object.create({ getSafeAreaInsets: () => zero });
    expect(() =>
      withRootSafeArea(view, zero, () => {
        throw new Error('layout');
      }),
    ).toThrow('layout');
    expect(Object.hasOwn(view, 'getSafeAreaInsets')).toBe(false);
  });
});
