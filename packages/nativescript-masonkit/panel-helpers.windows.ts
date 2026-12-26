declare const Microsoft: any;

let engine: NativeScript.Mason.Mason | undefined;
// The runtime calls instance methods at well under half the cost of static ones.
export function masonEngine(): NativeScript.Mason.Mason {
  return (engine ??= NativeScript.Mason.Mason.Instance());
}

export function masonDelegate<T extends Function>(type: string, fn: T): T {
  return (globalThis as any).NSWinRT.asDelegate(type, fn);
}

export function arrayBufferOf(buffer: any): ArrayBuffer {
  return (globalThis as any).NSWinRT.interop.arrayBufferFromBuffer(buffer) as ArrayBuffer;
}
