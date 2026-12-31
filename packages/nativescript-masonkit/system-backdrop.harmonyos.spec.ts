import { beforeEach, describe, expect, it, vi } from 'vitest';
import { Style } from './style';

const setSystemBackdrop = vi.fn();

function make(pseudo?: number) {
  const view = {};
  const style: any = Object.create(Style.prototype);
  Object.defineProperty(style, 'nativeView', { value: view });
  style._windowsCss = new Map();
  style._pseudo = pseudo;
  return { style, view };
}

describe('-mason-backdrop', () => {
  beforeEach(() => {
    setSystemBackdrop.mockClear();
    vi.stubGlobal('mason_ohos_set_system_backdrop', setSystemBackdrop);
  });

  it.each(['system', 'system-light', 'system-dark'])('%s uses the blur of the system', (value) => {
    const { style, view } = make();
    style['-mason-backdrop'] = value;
    expect(setSystemBackdrop).toHaveBeenLastCalledWith(view, true);
    expect(style.masonBackdrop).toBe(value);
  });

  it.each(['css', '', undefined])('%s filters as written', (value) => {
    const { style, view } = make();
    style.masonBackdrop = 'system';
    style.masonBackdrop = value;
    expect(setSystemBackdrop).toHaveBeenLastCalledWith(view, false);
  });

  it('keeps a pseudo-class value apart', () => {
    const { style, view } = make(1);
    style.masonBackdrop = 'system';
    expect(setSystemBackdrop).toHaveBeenLastCalledWith(view, true);
    expect(style.masonBackdrop).toBe('');
  });
});
