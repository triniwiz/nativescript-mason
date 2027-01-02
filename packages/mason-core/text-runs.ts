import { textNode_ } from './symbols';
import type { MasonNodeKind } from './framework-registry';

/** True when `children` (a MasonKit `_children` list) holds the text run built for `node`. */
export function hasTextRun(children: readonly any[], node: unknown): boolean {
  return children.some((child: any) => child?.[textNode_]?.['__raw__'] === node);
}

export interface TextRunReconcileOptions {
  trimLeading?: boolean;
  trimTrailing?: boolean;
}

export interface TextRunReconcileContext {
  _children: any[];
  _invalidateAttachCursor?(): void;
  _nativeRemoveChildNode(node: any, index: number): void;
  _updateTextNode(
    node: any,
    operation: {
      type: 'add' | 'replace' | 'insert';
      index?: number;
      isBreak?: boolean;
    } | null,
    textOverride?: string,
  ): void;
}

function isAsciiSpace(code: number): boolean {
  return code === 32 || code === 9 || code === 10 || code === 12 || code === 13;
}

function trimLeadingAscii(text: string): string {
  let start = 0;
  const len = text.length;
  while (start < len && isAsciiSpace(text.charCodeAt(start))) start++;
  return start === 0 ? text : start === len ? '' : text.slice(start);
}

function trimTrailingAscii(text: string): string {
  let end = text.length;
  while (end > 0 && isAsciiSpace(text.charCodeAt(end - 1))) end--;
  return end === text.length ? text : end === 0 ? '' : text.slice(0, end);
}

/**
 * Reconcile the native text runs in `context._children` with the host
 * framework's child nodes.
 *
 * `_children` holds one slot per box: elements and non-empty text runs. The
 * framework's node list also carries nodes that generate no box on the web,
 * and every framework has them - comment anchors for conditional/list
 * rendering and empty text nodes. Neither gets a native run, so run indices
 * come from counting slots, never from a node's position in the framework
 * list. `classify` maps each framework node to its kind: `text` (a run),
 * `break` (a `<br>` run), `element` (a slot with no run) or `none` (no slot).
 */
export function reconcileTextRuns(context: TextRunReconcileContext, nodes: any[], classify: (node: any) => MasonNodeKind, options?: TextRunReconcileOptions): void {
  const trimLeading = options?.trimLeading ?? true;
  const trimTrailing = options?.trimTrailing ?? true;
  // A `<br>` that the host already inserted as a `Br` placeholder element
  // (Vue/Angular metas do) is a slot of its own; only synthesise a break run
  // for a framework node MasonKit has no child for.
  const kinds = new Array<MasonNodeKind>(nodes.length);
  const texts = new Array<string | undefined>(nodes.length);
  for (let i = 0; i < nodes.length; i++) {
    const n = nodes[i];
    const kind = classify(n);
    const resolved = kind === 'break' && context._children.indexOf(n) > -1 ? 'element' : kind;
    kinds[i] = resolved;
    if (resolved === 'text') {
      texts[i] = String(n.text ?? n.data ?? '');
    }
  }

  if (trimLeading) {
    for (let i = 0; i < nodes.length; i++) {
      const kind = kinds[i];
      if (kind === 'none') continue;
      if (kind !== 'text') break;
      const trimmed = trimLeadingAscii(texts[i]!);
      texts[i] = trimmed;
      if (trimmed !== '') break;
    }
  }

  if (trimTrailing) {
    for (let i = nodes.length - 1; i >= 0; i--) {
      const kind = kinds[i];
      if (kind === 'none') continue;
      if (kind !== 'text') break;
      const trimmed = trimTrailingAscii(texts[i]!);
      texts[i] = trimmed;
      if (trimmed !== '') break;
    }
  }

  const live = new Set<any>();
  for (let i = 0; i < nodes.length; i++) {
    if (kinds[i] === 'break' || (kinds[i] === 'text' && texts[i] !== '')) {
      live.add(nodes[i]);
    }
  }

  context._invalidateAttachCursor?.();

  // Drop native runs whose framework node is gone or has become empty.
  for (let i = context._children.length - 1; i >= 0; i--) {
    const child = context._children[i] as any;
    const raw = child?.[textNode_]?.['__raw__'];
    if (raw && !live.has(raw)) {
      context._nativeRemoveChildNode(child[textNode_], i);
      context._children.splice(i, 1);
    }
  }

  let slot = 0;
  for (let i = 0; i < nodes.length; i++) {
    const node = nodes[i];
    const kind = kinds[i];
    if (kind === 'none' || (kind === 'text' && texts[i] === '')) {
      continue;
    }
    if (kind === 'element') {
      slot++;
      continue;
    }
    const existingIndex = context._children.findIndex((child: any) => child?.[textNode_]?.['__raw__'] === node);
    if (existingIndex === slot) {
      // Same node in the same slot: update the run's text in place.
      context._updateTextNode(node, null, texts[i]);
    } else {
      if (existingIndex > -1) {
        const existing = context._children[existingIndex] as any;
        context._nativeRemoveChildNode(existing[textNode_], existingIndex);
        context._children.splice(existingIndex, 1);
      }
      context._updateTextNode(node, { type: 'insert', index: slot, isBreak: kind === 'break' }, texts[i]);
    }
    slot++;
  }
}
