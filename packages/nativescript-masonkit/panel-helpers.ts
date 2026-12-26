// Windows and Linux only (panel-helpers.windows.ts, panel-helpers.linux.ts); shared callers stay behind __WINDOWS__ / __LINUX__.

export function masonEngine(): NativeScript.Mason.Mason {
  throw new Error('masonEngine is only available on Windows');
}

export function masonDelegate<T extends Function>(_type: string, fn: T): T {
  return fn;
}

export function arrayBufferOf(buffer: any): ArrayBuffer {
  return buffer as ArrayBuffer;
}
