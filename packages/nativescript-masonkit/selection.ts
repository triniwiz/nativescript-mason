import { DOMRect, unionOf } from './dom-rect';
import { nativeOf, rectsFrom } from './geometry';
import { masonEngine } from './panel-helpers';
import { flushStyleSyncs } from './style';

function selectedText(): string {
  if (__ANDROID__) return org.nativescript.mason.masonkit.TextSelection.text();
  if (__APPLE__) return MasonTextSelection.text;
  return masonEngine().SelectionText?.() ?? '';
}

function selectedRects(): DOMRect[] {
  if (__ANDROID__) return rectsFrom(org.nativescript.mason.masonkit.TextSelection.rects());
  if (__APPLE__) return rectsFrom(MasonTextSelection.rects);
  return rectsFrom(masonEngine().SelectionRects?.());
}

function select(native: any): void {
  if (__ANDROID__) org.nativescript.mason.masonkit.TextSelection.select(native);
  else if (__APPLE__) MasonTextSelection.select(native);
  else masonEngine().Select?.(native);
}

/** What is selected, read when asked. */
export class Range {
  get collapsed(): boolean {
    return !selectedText();
  }

  getClientRects(): DOMRect[] {
    return selectedRects();
  }

  /** Where the selection is in its window, in CSS pixels: the place for a toolbar. */
  getBoundingClientRect(): DOMRect {
    return unionOf(selectedRects());
  }

  toString(): string {
    return selectedText();
  }
}

/** The app's selected text. Text is selectable where `user-select` allows it. */
export class Selection {
  get isCollapsed(): boolean {
    return !selectedText();
  }

  get type(): 'None' | 'Range' {
    return selectedText() ? 'Range' : 'None';
  }

  get rangeCount(): number {
    return selectedText() ? 1 : 0;
  }

  getRangeAt(index: number): Range {
    if (index !== 0 || !selectedText()) throw new RangeError(`${index} is not a valid index.`);
    return new Range();
  }

  /** Selects everything selectable in an element. */
  selectAllChildren(element: any): void {
    const native = nativeOf(element);
    if (!native) return;
    flushStyleSyncs();
    select(native);
  }

  removeAllRanges(): void {
    select(null);
  }

  empty(): void {
    select(null);
  }

  toString(): string {
    return selectedText();
  }
}

const selection = new Selection();

export function getSelection(): Selection {
  return selection;
}
