import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { styleUnderTest } from '../../tools/testing/mason-test-kit/style-under-test';
import { setAppFolder } from './app-folder';

const calls: Array<[string, unknown[]]> = [];
let result = 0;

beforeEach(() => {
  calls.length = 0;
  result = 0;
  (globalThis as any).NativeScript = {
    Mason: {
      Css: {
        SetAppFolder: (...args: unknown[]) => calls.push(['folder', args]),
        SetBackground: (...args: unknown[]) => {
          calls.push(['background', args]);
          return result;
        },
      },
    },
  };
});

afterEach(() => {
  delete (globalThis as any).NativeScript;
});

describe('backgrounds go to the shared parser', () => {
  it('passes each property and its raw value', () => {
    const t = styleUnderTest();
    const svg = "data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg'><linearGradient id='g'/></svg>";
    (t.style as any).applyWindowsCssString('background', `url("${svg}") center / contain no-repeat`);
    (t.style as any).applyWindowsCssString('background-position-x', 'right 4px');
    const sent = calls.filter(([name]) => name === 'background').map(([, args]) => args.slice(1));
    expect(sent).toEqual([
      [0, `url("${svg}") center / contain no-repeat`],
      [3, 'right 4px'],
    ]);
  });

  it('sends the app folder only when it changes', () => {
    const t = styleUnderTest();
    (t.style as any).applyWindowsCssString('background-image', 'url(~/a.png)');
    (t.style as any).applyWindowsCssString('background-size', 'cover');
    setAppFolder('C:\\preview\\app');
    (t.style as any).applyWindowsCssString('background-size', 'contain');
    setAppFolder(null);
    const folders = calls.filter(([name]) => name === 'folder').map(([, args]) => args[0]);
    expect(folders.slice(-1)).toEqual(['C:\\preview\\app']);
    expect(new Set(folders).size).toBe(folders.length);
  });

  it('applies the shorthand colour it returns', () => {
    const t = styleUnderTest();
    result = 2 ** 32 + 0xff336699;
    (t.style as any).applyWindowsCssString('background', 'url(a.png) #336699');
    expect((t.style as any).backgroundColor >>> 0).toBe(0xff336699);
    result = -1;
    (t.style as any).applyWindowsCssString('background', 'bogus');
    expect((t.style as any).backgroundColor >>> 0).toBe(0xff336699);
  });
});
