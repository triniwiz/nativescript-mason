import { Application, Screen, Utils } from '@nativescript/core';
import { systemModule } from '@nativescript/core/utils/arkts.harmonyos';
import { host } from 'ns:arkts';

const enum Wake {
  Draw = 0,
  Frame = 1,
  Timer = 2,
}

const draw = () => mason_ohos_run(Wake.Draw);
const frame = () => mason_ohos_run(Wake.Frame);
const timer = () => mason_ohos_run(Wake.Timer);

const wake = (kind: number, delay: number) => {
  if (kind === Wake.Draw) queueMicrotask(draw);
  else if (kind === Wake.Frame) requestAnimationFrame(frame);
  else setTimeout(timer, delay);
};

const views = new Map<number, WeakRef<any>>();

export function viewForWidget(widget: interop.Pointer): any {
  return views.get(widget.toNumber())?.deref();
}

// Core ignores a request made during its own layout pass.
const resize = (widget: interop.Pointer) => {
  const view = viewForWidget(widget);
  if (view) queueMicrotask(() => view.requestLayout());
};

// CSS cursors by the name of ArkUI's PointerStyle.
const CURSORS: Record<string, string> = {
  pointer: 'HAND_POINTING',
  text: 'TEXT_CURSOR',
  'vertical-text': 'HORIZONTAL_TEXT_CURSOR',
  crosshair: 'CROSS',
  move: 'MOVE',
  'all-scroll': 'MOVE',
  grab: 'HAND_OPEN',
  grabbing: 'HAND_GRABBING',
  help: 'HELP',
  wait: 'LOADING',
  progress: 'RUNNING',
  'not-allowed': 'CURSOR_FORBID',
  'no-drop': 'CURSOR_FORBID',
  copy: 'CURSOR_COPY',
  'zoom-in': 'ZOOM_IN',
  'zoom-out': 'ZOOM_OUT',
  'ew-resize': 'WEST_EAST',
  'e-resize': 'EAST',
  'w-resize': 'WEST',
  'ns-resize': 'NORTH_SOUTH',
  'n-resize': 'NORTH',
  's-resize': 'SOUTH',
  'nesw-resize': 'NORTH_EAST_SOUTH_WEST',
  'ne-resize': 'NORTH_EAST',
  'sw-resize': 'SOUTH_WEST',
  'nwse-resize': 'NORTH_WEST_SOUTH_EAST',
  'nw-resize': 'NORTH_WEST',
  'se-resize': 'SOUTH_EAST',
  'col-resize': 'RESIZE_LEFT_RIGHT',
  'row-resize': 'RESIZE_UP_DOWN',
};

const showCursor = (name: string) => {
  const controller = host.uiContext?.getCursorController?.();
  const style = CURSORS[name];
  if (style) controller?.setCursor(systemModule('@ohos.multimodalInput.pointer').PointerStyle[style]);
  else controller?.restoreDefault();
};

const announce = (text: string) => {
  const accessibility = systemModule('@ohos.accessibility');
  accessibility
    .sendAccessibilityEvent({
      type: 'announceForAccessibility',
      bundleName: host.context.applicationInfo.name,
      triggerAction: 'common',
      textAnnouncedForAccessibility: text,
    })
    .catch(() => {});
};

const SUFFIX = /^\.\w+$/;

const pickFiles = (element: interop.Pointer, multiple: boolean, accept: string) => {
  const picker = systemModule('@ohos.file.picker');
  const options = new picker.DocumentSelectOptions();
  if (!multiple) options.maxSelectNumber = 1;
  const suffixes = accept.split(',').map((type) => type.trim());
  if (suffixes.every((suffix) => SUFFIX.test(suffix))) options.fileSuffixFilters = suffixes;
  const address = element.toNumber();
  mason_ohos_hold(element);
  new picker.DocumentViewPicker(host.context)
    .select(options)
    .then((uris: string[]) => {
      const { FileUri } = systemModule('@ohos.file.fileuri');
      if (uris?.length) mason_ohos_input_set_files(new interop.Pointer(address) as any, uris.map((uri) => new FileUri(uri).path).join('\n'));
    })
    .catch(() => {})
    .then(() => mason_ohos_release(new interop.Pointer(address) as any));
};

const syncWindow = () => mason_ohos_set_window(Utils.layout.getDisplayDensity(), Screen.mainScreen.widthDIPs, Screen.mainScreen.heightDIPs);

mason_ohos_start(wake as any, resize as any, showCursor as any);
mason_ohos_set_announcer(announce as any);
mason_ohos_set_file_picker(pickFiles as any);
syncWindow();
Application.on(Application.orientationChangedEvent, syncWindow);
Application.on(Application.displayedEvent, syncWindow);
Application.on(Application.foregroundEvent, () => mason_ohos_set_active(true));
Application.on(Application.backgroundEvent, () => mason_ohos_set_active(false));

export function prepare(): void {}

const held = new WeakSet<object>();
const holders = new Map<number, number>();
let lastHolder = 0;

export function hold(object: interop.Pointer): void {
  mason_ohos_hold(object as any);
}

export function release(object: interop.Pointer): void {
  views.delete(object.toNumber());
  mason_ohos_release(object as any);
}

const gone = new FinalizationRegistry<[number, number]>(([address, holder]) => {
  if (holders.get(address) !== holder) return;
  holders.delete(address);
  mason_ohos_set_view(new interop.Pointer(address) as any, false);
});

/** Core gives the node of a destroyed view to a new one, which is known by its new pointer. */
export function holdView(view: interop.Pointer): void {
  if (held.has(view)) return;
  held.add(view);
  const address = view.toNumber();
  holders.set(address, ++lastHolder);
  gone.register(view, [address, lastHolder]);
  mason_ohos_set_view(view as any, true);
}

export function measureView(view: any, widthSpec: number, heightSpec: number): void {
  view.measure(widthSpec, heightSpec);
}

export function layoutView(view: any, x: number, y: number, width: number, height: number): void {
  view.measure(Utils.layout.makeMeasureSpec(width, Utils.layout.EXACTLY), Utils.layout.makeMeasureSpec(height, Utils.layout.EXACTLY));
  view.layout(x, y, x + width, y + height);
}

export function bindView(view: any): void {
  const widget = view.nativeViewProtected;
  if (!widget) return;
  holdView(widget);
  views.set(widget.toNumber(), new WeakRef(view));
  view._setLayoutPass(() => mason_gtk_invalidate_foreign(widget));
}

export function unbindView(view: any): void {
  const widget = view.nativeViewProtected;
  if (widget) views.delete(widget.toNumber());
  view._setLayoutPass(null);
}

export function layOutRoot(view: any, width: number, height: number): void {
  const widget = view.nativeViewProtected;
  const address = widget.toNumber();
  if (views.get(address)?.deref() !== view) views.set(address, new WeakRef(view));
  mason_ohos_layout(widget, width, height);
}
