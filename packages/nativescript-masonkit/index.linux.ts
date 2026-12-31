import './core-host';
import './native.linux';
export { View } from './view';
export { Img } from './img';
export { Text } from './text';
export { Scroll } from './scroll';
export { Button } from './button';
export { Input } from './input';
export { Br } from './br';
export { TextNode } from './text-node';
// The data-bound list; `Ul`, `Ol` and `Li` are the HTML elements from './web'.
export { OrderedList, UnorderedList } from './list';
export { TextArea } from './textarea';
export * from './web';
export { DOMRect } from './dom-rect';
export * from './selection';
export * from './resize-observer';
export * from './computed-style';
export * from './intersection-observer';
import './inner-html-builder';

export { setCssDiagnostics, getCssDiagnostics, clearCssDiagnostics, formatCssDiagnostics, cssDiagnosticsEnabled } from './diagnostics';
export { setCssUnitContext, cssUnits } from './units';
export { setAppFolder } from './app-folder';
export { frameworkRegistry, readChildNodes, readLinkedList, type MasonFrameworkAdapter, type MasonNodeKind } from './framework-registry';
export { hasTextRun } from './text-runs';
import { registerAppFontsDirectory } from './fonts';
export { registerAppFontsDirectory };
export * from './core-exports';

registerAppFontsDirectory();

export type BoxShadowRenderMode = 'auto' | 'render-node' | 'software';

// Android-only shadow backend overrides; Windows and Linux draw shadows natively.
export function setBoxShadowRenderMode(_mode: BoxShadowRenderMode): void {}

export function setBoxShadowSoftwareRasterScale(_scale: number | null): void {}
