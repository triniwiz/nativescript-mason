// Windows, Linux and HarmonyOS only (panel-helpers.<platform>.ts); shared callers stay behind their constants.

export function masonEngine(): NativeScript.Mason.Mason {
  throw new Error('masonEngine is only available on Windows');
}

export function masonDelegate<T extends Function>(_type: string, fn: T): T {
  return fn;
}

export function arrayBufferOf(buffer: any): ArrayBuffer {
  return buffer as ArrayBuffer;
}
