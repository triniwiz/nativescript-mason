import { describe, expect, it, vi } from 'vitest';
import { Style } from './style';

vi.hoisted(() => {
  (globalThis as any).interop ??= new Proxy({}, { get: () => class {} });
  (globalThis as any).NSObject ??= class {
    static extend() {
      return class {};
    }
  };
});

function make(pseudo?: number) {
  const native = { backdrop: '' };
  const setPseudoString = vi.fn();
  const style: any = Object.create(Style.prototype);
  Object.defineProperty(style, 'nativeView', { value: {} });
  Object.defineProperty(style, 'appleStyle', { value: native });
  Object.defineProperty(style, 'nativeNode', { value: { setPseudoString } });
  style._pseudo = pseudo;
  return { style, native, setPseudoString };
}

describe('-mason-backdrop', () => {
  it('reaches the native style, and is cleared with it', () => {
    const { style, native } = make();
    style['-mason-backdrop'] = 'system-dark';
    expect(native.backdrop).toBe('system-dark');
    expect(style.masonBackdrop).toBe('system-dark');
    style.masonBackdrop = undefined;
    expect(native.backdrop).toBe('');
  });

  it('keeps a pseudo-class value apart', () => {
    const { style, native, setPseudoString } = make(1);
    style.masonBackdrop = 'system';
    expect(native.backdrop).toBe('');
    expect(setPseudoString).toHaveBeenCalledWith(1, '-mason-backdrop', 'system');
  });
});
