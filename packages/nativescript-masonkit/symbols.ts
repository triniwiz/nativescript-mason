export const native_ = Symbol('[[native]]');
export const style_ = Symbol('[[style]]');
// On a mason Style: the element's own display, kept from before `display` was first set.
export const elementDisplay_ = Symbol('[[elementDisplay]]');
export const isTextChild_ = Symbol('[[isTextChild]]');
export const isText_ = Symbol('[[isText]]');
// On a heading: its UA font size as a fraction of the parent's (h2 is 1.5).
export const uaFontScale_ = Symbol('[[uaFontScale]]');
export const isMasonView_ = Symbol('[[isMasonView]]');
export const text_ = Symbol('[[text]]');
// On a `::before` or `::after`.
export const generated_ = Symbol('[[generated]]');
export const isPlaceholder_ = Symbol('[[isPlaceholder]]');
export const textNode_ = Symbol('[[textNode]]');
export const textNodeIndex_ = Symbol('[[textNodeIndex]]');
export const textNodeProxied_ = Symbol('[[textNodeProxied]]');
export const pseudoStyles_ = Symbol('[[pseudoStyles]]');
// Cache slot for the synthetic text node `[textProperty.setNative]` uses when
// no real framework DOM child backs the text (see common.ts) — lets repeat
// writes reuse/update it instead of allocating a fresh native text run every
// time.
export const emptyTextNode_ = Symbol('[[emptyTextNode]]');

// Per-corner / per-side caches for the CSS-class border-radius and
// border-color longhands core's shorthand expansion hands us — see
// `common.ts`. Kept on the view so each longhand can recompose the shorthand
// string the native side actually parses.
export const borderRadiusCorners_ = Symbol('[[borderRadiusCorners]]');

// Overridden `Event.type`, when a host framework's DOM shim relabels the
// event on its way to JS listeners — see `Event` in `common.ts`.
export const eventType_ = Symbol('[[eventType]]');

export const nativeListeners_ = Symbol('[[nativeListeners]]');
export const tabIndex_ = Symbol('[[tabIndex]]');
export const aria_ = Symbol('[[aria]]');
export const touchAction_ = Symbol('[[touchAction]]');

export const pointerEvents_ = Symbol('[[pointerEvents]]');
export const userSelect_ = Symbol('[[userSelect]]');
export const cursor_ = Symbol('[[cursor]]');
export const title_ = Symbol('[[title]]');

/** Rewrites a view's logical borders, corners and overflow (and, unless passed false, its descendants') after its writing mode or direction changed. */
export const remapLogicalBoxes_ = Symbol('[[remapLogicalBoxes]]');
/** Physical longhands a logical declaration writes now, by name. */
export const logicallySet_ = Symbol('[[logicallySet]]');

/** CSS names a style attribute wrote natively (Windows, Linux): core's lower-priority values skip them. */
export const inlineNative_ = Symbol('[[inlineNative]]');

/** Set on elements whose user-agent style includes inherited text properties. */
export const uaText_ = Symbol('[[uaText]]');
export const ownTextColor_ = Symbol('[[ownTextColor]]');
