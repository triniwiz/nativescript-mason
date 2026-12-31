import './core-host';
export { nativeOf, clientRects, rectsFrom, boundingRect, offsetBox, offsetParentOf, coalesced } from '@triniwiz/mason-core/geometry';
export type { OffsetBox } from '@triniwiz/mason-core/geometry';
import type { View } from '@nativescript/core/ui/core/view';

export type Target = View;
