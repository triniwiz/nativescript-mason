// Windows and Linux only (scroller.windows.ts, scroller.linux.ts).
export function createScroller(_content: any): any {
  throw new Error('createScroller is only available on Windows and Linux');
}

export function rootNativeView(view: any, _parent: unknown): any {
  return view;
}
