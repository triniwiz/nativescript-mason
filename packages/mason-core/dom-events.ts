import { IS_ANDROID, IS_APPLE, IS_HARMONYOS, IS_LINUX, IS_WINDOWS } from './platform';
import { getMasonHost } from './host';
import { eventType_, native_ } from './symbols';

export const POINTER_EVENTS = new Set(['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'pointerover', 'pointerout', 'pointerenter', 'pointerleave', 'gotpointercapture', 'lostpointercapture']);

// Events whose names have more than one word.
export const COMPOUND_EVENTS = new Set([...POINTER_EVENTS, 'keydown', 'keyup', 'focusin', 'focusout', 'beforeinput', 'compositionstart', 'compositionupdate', 'compositionend', 'scrollend', 'selectstart', 'selectionchange', 'transitionrun', 'transitionstart', 'transitionend', 'transitioncancel']);

function defaultNativeViewFor(owner: any): any {
  const host = getMasonHost();
  if (host.nativeViewFor) return host.nativeViewFor(owner);
  return owner?.nativeViewProtected ?? owner?.[native_];
}

function defaultResolveNativeOwner(nativeTarget: any): any {
  return getMasonHost().resolveNativeOwner?.(nativeTarget) ?? null;
}

function defaultFindOwnerForNativeView(root: any, nativeTarget: any): any {
  const host = getMasonHost();
  if (host.findOwnerForNativeView) return host.findOwnerForNativeView(root, nativeTarget);
  return null;
}

export class Event {
  [native_]: any;
  [eventType_]: string | undefined;

  get bubbles() {
    if (IS_ANDROID) {
      return this[native_]?.getBubbles();
    }

    if (IS_APPLE) {
      return this[native_]?.bubbles;
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.Bubbles ?? false;
    }

    return false;
  }

  get cancelable() {
    if (IS_ANDROID) {
      return this[native_]?.getCancelable();
    }

    if (IS_APPLE) {
      return this[native_]?.cancelable;
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.Cancelable ?? false;
    }

    return false;
  }

  get isComposing() {
    if (IS_ANDROID) {
      return this[native_]?.isComposing();
    }

    if (IS_APPLE) {
      return this[native_]?.isComposing;
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.IsComposing ?? false;
    }

    return false;
  }

  get timeStamp() {
    if (IS_ANDROID) {
      return this[native_]?.getTimeStamp();
    }

    if (IS_APPLE) {
      return this[native_]?.timeStamp;
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.TimeStamp ?? 0;
    }

    return 0;
  }

  get defaultPrevented() {
    if (IS_ANDROID) {
      return this[native_]?.getDefaultPrevented();
    }

    if (IS_APPLE) {
      return this[native_]?.defaultPrevented;
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.DefaultPrevented ?? false;
    }

    return false;
  }

  get propagationStopped() {
    if (IS_ANDROID) {
      return this[native_]?.getPropagationStopped();
    }

    if (IS_APPLE) {
      return this[native_]?.propagationStopped;
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.PropagationStopped ?? false;
    }

    return false;
  }

  get immediatePropagationStopped() {
    if (IS_ANDROID) {
      return this[native_]?.getImmediatePropagationStopped();
    }

    if (IS_APPLE) {
      return this[native_]?.immediatePropagationStopped;
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.ImmediatePropagationStopped ?? false;
    }

    return false;
  }

  get currentTarget() {
    // DOM semantics: the element the listener is attached to, not the raw
    // native view. `_target` is set to that same owner at every dispatch
    // site (_registerNativeEvent), so reuse it here.
    return (this as any)['_target'];
  }

  stopImmediatePropagation(): void {
    if (IS_ANDROID) {
      return this[native_]?.stopImmediatePropagation();
    }

    if (IS_APPLE) {
      return this[native_]?.stopImmediatePropagation();
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.StopImmediatePropagation();
    }
  }

  stopPropagation(): void {
    if (IS_ANDROID) {
      return this[native_]?.stopPropagation();
    }

    if (IS_APPLE) {
      return this[native_]?.stopPropagation();
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.StopPropagation();
    }
  }

  preventDefault(): void {
    if (IS_ANDROID) {
      return this[native_]?.preventDefault();
    }

    if (IS_APPLE) {
      return this[native_]?.preventDefault();
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.PreventDefault();
    }
  }

  // Writable on purpose, unlike the DOM's read-only `Event.type`. Aliases
  // (e.g. 'tap') are folded onto the native name ('click') before the event
  // reaches JS; a host framework's DOM shim relabels it back to the name the
  // listener was registered under and re-dispatches, which needs a working
  // setter or the relabel is silently dropped and the listener never fires.
  get type(): string {
    const override = this[eventType_];
    if (override !== undefined) {
      return override;
    }
    if (IS_ANDROID) {
      return this[native_]?.getType();
    }
    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.Type;
    }
    return this[native_]?.type;
  }

  set type(value: string) {
    this[eventType_] = value;
  }

  // DOM MouseEvent.button: 0 = primary button. Mason's touch-originated
  // click has no native concept of mouse buttons, but callers checking
  // `e.button === 0` (e.g. a router's <Link> onClick guard) expect this.
  get button(): number {
    return 0;
  }

  set button(_: number) {}

  get target(): any {
    // The element the event started at, which differs from currentTarget once it bubbles.
    const nativeEvent = this[native_];
    const nativeTarget = IS_ANDROID ? nativeEvent?.getTarget?.() : IS_APPLE ? nativeEvent?.target : IS_WINDOWS || IS_LINUX || IS_HARMONYOS ? nativeEvent?.Target : null;
    const current = (this as any)['_target'];
    if (nativeTarget && nativeTarget !== defaultNativeViewFor(current)) {
      const found = defaultResolveNativeOwner(nativeTarget) ?? defaultFindOwnerForNativeView(current, nativeTarget);
      if (found) return found;
    }
    return current;
  }

  set target(_: any) {}

  get object(): any {
    return (this as any)['_target'];
  }

  get eventName(): string {
    return this.type;
  }
  set currentTarget(_: any) {}
  set bubbles(_: boolean) {}
  set cancelable(_: boolean) {}
  set timeStamp(_: number) {}
  set defaultPrevented(_: boolean) {}
}

export class InputEvent extends Event {
  get data() {
    if (IS_ANDROID) {
      if (this[native_] instanceof org.nativescript.mason.masonkit.events.FileInputEvent) {
        const data = this[native_]?.getRawData();
        if (!data) {
          return null;
        }
        const ret = [];
        const size = data.size();
        for (let i = 0; i < size; i++) {
          ret.push(data.get(i).toString());
        }
        return ret;
      }
      return this[native_]?.getData();
    }

    if (IS_APPLE) {
      if (this[native_] instanceof MasonFileInputEvent) {
        const data = this[native_]?.rawData;
        if (!data) {
          return null;
        }
        const ret = [];
        const size = data.count;
        for (let i = 0; i < size; i++) {
          const item = data.objectAtIndex(i);
          ret.push(item.absoluteString);
        }
        return ret;
      }

      return this[native_]?.data;
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      const files = this[native_]?.Files;
      if (Array.isArray(files)) return files;
      if (files) {
        const ret = [];
        const size = files.Size;
        for (let i = 0; i < size; i++) {
          ret.push(files.GetAt(i));
        }
        return ret;
      }
      // An empty string for an edit without text, unless it emptied a composition.
      return this[native_]?.Data || (this.inputType === 'insertCompositionText' ? '' : null);
    }

    return false;
  }

  get inputType() {
    if (IS_ANDROID) {
      return this[native_]?.getInputType();
    }

    if (IS_APPLE) {
      return this[native_]?.inputType;
    }

    if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) {
      return this[native_]?.InputType ?? '';
    }

    return false;
  }
}

export class CompositionEvent extends Event {
  get data(): string {
    const native = this[native_];
    return (IS_ANDROID ? native?.getData() : (native?.Data ?? native?.data)) ?? '';
  }
}

export class KeyboardEvent extends Event {
  get key(): string {
    const native = this[native_];
    return native?.Key ?? native?.key ?? '';
  }

  /** The physical key, whatever the layout: `KeyA`, `ArrowLeft`, `Space`. */
  get code(): string {
    const native = this[native_];
    return native?.Code ?? native?.code ?? '';
  }

  get repeat(): boolean {
    const native = this[native_];
    return native?.Repeat ?? native?.repeat ?? false;
  }

  get ctrlKey(): boolean {
    const native = this[native_];
    return native?.CtrlKey ?? native?.ctrlKey ?? false;
  }

  get shiftKey(): boolean {
    const native = this[native_];
    return native?.ShiftKey ?? native?.shiftKey ?? false;
  }

  get altKey(): boolean {
    const native = this[native_];
    return native?.AltKey ?? native?.altKey ?? false;
  }

  get metaKey(): boolean {
    const native = this[native_];
    return native?.MetaKey ?? native?.metaKey ?? false;
  }
}

// Reads a native PointerEvent field: a Kotlin getter, an Obj-C property, or a WinRT/GTK PascalCase property.
function pointerField(event: Event, name: string, androidGetter: string, pascal: string): any {
  const native = event[native_];
  if (!native) return undefined;
  if (IS_ANDROID) return native[androidGetter]?.();
  if (IS_APPLE) return native[name];
  if (IS_WINDOWS || IS_LINUX || IS_HARMONYOS) return native[pascal];
  return undefined;
}

function relatedTargetOf(event: Event): any {
  const related = pointerField(event, 'relatedTarget', 'getRelatedTarget', 'RelatedTarget');
  if (!related) return null;
  const known = defaultResolveNativeOwner(related);
  if (known) return known;
  // It can be anywhere in the tree, not just under the listener.
  let root = (event as any)['_target'];
  while (root?.parent) root = root.parent;
  const found: any = defaultFindOwnerForNativeView(root, related);
  found?._rememberNativeOwner?.(related);
  return found;
}

/** DOM FocusEvent: `relatedTarget` is the element the focus came from or goes to. */
export class FocusEvent extends Event {
  get relatedTarget(): any {
    return relatedTargetOf(this);
  }
}

/** DOM PointerEvent. Coordinates are CSS pixels; client coordinates are relative to the window. */
export class PointerEvent extends Event {
  private _num(name: string): number {
    const pascal = name[0].toUpperCase() + name.slice(1);
    return pointerField(this, name, 'get' + pascal, pascal) ?? 0;
  }

  private _flag(name: string): boolean {
    const pascal = name[0].toUpperCase() + name.slice(1);
    return !!pointerField(this, name, 'get' + pascal, pascal);
  }

  get pointerId(): number {
    return this._num('pointerId');
  }
  get pointerType(): string {
    return pointerField(this, 'pointerType', 'getPointerType', 'PointerType') ?? '';
  }
  get isPrimary(): boolean {
    return !!pointerField(this, 'isPrimary', 'isPrimary', 'IsPrimary');
  }
  get clientX(): number {
    return this._num('clientX');
  }
  get clientY(): number {
    return this._num('clientY');
  }
  get screenX(): number {
    return this._num('screenX');
  }
  get screenY(): number {
    return this._num('screenY');
  }
  get pageX(): number {
    return this.clientX;
  }
  get pageY(): number {
    return this.clientY;
  }
  get x(): number {
    return this.clientX;
  }
  get y(): number {
    return this.clientY;
  }
  /** Relative to the target element's top-left corner. */
  get offsetX(): number {
    return this._num('offsetX');
  }
  get offsetY(): number {
    return this._num('offsetY');
  }
  get movementX(): number {
    return this._num('movementX');
  }
  get movementY(): number {
    return this._num('movementY');
  }
  get button(): number {
    return this._num('button');
  }
  set button(_: number) {}
  get buttons(): number {
    return this._num('buttons');
  }
  get width(): number {
    return this._num('width') || 1;
  }
  get height(): number {
    return this._num('height') || 1;
  }
  get pressure(): number {
    return this._num('pressure');
  }
  get tangentialPressure(): number {
    return this._num('tangentialPressure');
  }
  get tiltX(): number {
    return this._num('tiltX');
  }
  get tiltY(): number {
    return this._num('tiltY');
  }
  get twist(): number {
    return this._num('twist');
  }
  get ctrlKey(): boolean {
    return this._flag('ctrlKey');
  }
  get shiftKey(): boolean {
    return this._flag('shiftKey');
  }
  get altKey(): boolean {
    return this._flag('altKey');
  }
  get metaKey(): boolean {
    return this._flag('metaKey');
  }

  /** pointerover/out/enter/leave: the element the pointer came from or went to. */
  get relatedTarget(): any {
    return relatedTargetOf(this);
  }

  getCoalescedEvents(): PointerEvent[] {
    return [this];
  }

  getPredictedEvents(): PointerEvent[] {
    return [];
  }
}

export function wrapNativeEvent(type: string): Event {
  if (POINTER_EVENTS.has(type)) return new PointerEvent();
  switch (type) {
    case 'beforeinput':
    case 'input':
      return new InputEvent();
    case 'keydown':
    case 'keyup':
      return new KeyboardEvent();
    case 'focus':
    case 'blur':
    case 'focusin':
    case 'focusout':
      return new FocusEvent();
    case 'compositionstart':
    case 'compositionupdate':
    case 'compositionend':
      return new CompositionEvent();
    default:
      return new Event();
  }
}
