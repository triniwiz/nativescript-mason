import { describe, expect, it, vi } from 'vitest';
import { Style } from './style';

vi.hoisted(() => {
  // The iOS modules look these up while loading.
  (globalThis as any).interop ??= new Proxy({}, { get: () => class {} });
  (globalThis as any).NSObject ??= class {
    static extend() {
      return class {};
    }
  };
});

function make(pseudo?: number) {
  const native = { backdrop: '' };
  const style: any = Object.create(Style.prototype);
  Object.defineProperty(style, 'nativeView', { value: {} });
  Object.defineProperty(style, 'appleStyle', { value: native });
  style._pseudo = pseudo;
  return { style, native };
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

  it('is left alone by a pseudo-class state', () => {
    const { style, native } = make(1);
    style.masonBackdrop = 'system';
    expect(native.backdrop).toBe('');
  });
});
