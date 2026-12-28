import { CssProperty, Style } from '@nativescript/core';
import { CssState } from '@nativescript/core/ui/styling/style-scope';
import { generated_, isMasonView_, isPlaceholder_ } from './symbols';

export type GeneratedSlot = '::before' | '::after';

declare module '@nativescript/core/ui/styling/style' {
  interface Style {
    /** What a `::before` or `::after` shows; it has no effect on other elements. */
    content: string;
  }
}

export const contentProperty = new CssProperty<Style, string>({ name: 'content', cssName: 'content', defaultValue: 'normal' });
contentProperty.register(Style);

const QUOTES: Record<string, string> = { 'open-quote': '\u201C', 'close-quote': '\u201D', 'no-open-quote': '', 'no-close-quote': '' };
const TOKEN = /\s*(?:"((?:[^"\\]|\\[^])*)"|'((?:[^'\\]|\\[^])*)'|attr\(\s*([\w-]+)\s*(?:,\s*(?:"((?:[^"\\]|\\[^])*)"|'((?:[^'\\]|\\[^])*)')\s*)?\)|([\w-]+)|(\/))\s*/y;

const unescape = (text: string) =>
  text.replace(/\\(?:([0-9a-f]{1,6})\s?|(\r\n|[\n\f])|([^]))/gi, (_, hex, newline, char) => {
    if (newline) return '';
    if (!hex) return char;
    const code = parseInt(hex, 16);
    return code && code <= 0x10ffff ? String.fromCodePoint(code) : '\uFFFD';
  });

/** The text a `content` value generates for `element`, null when it generates no box. */
export function generatedText(value: unknown, element: any): string | null {
  const css = typeof value === 'string' ? value.trim() : '';
  let text: string | null = null;
  TOKEN.lastIndex = 0;
  while (TOKEN.lastIndex < css.length) {
    const token = TOKEN.exec(css);
    if (!token) return null;
    const [, double, single, attribute, doubleFallback, singleFallback, keyword, slash] = token;
    // What follows is the alternative text.
    if (slash) return text;
    if (attribute) {
      const attrValue = element?.[attribute];
      const fallback = doubleFallback ?? singleFallback;
      text = (text ?? '') + (attrValue !== undefined && attrValue !== null ? String(attrValue) : fallback !== undefined ? unescape(fallback) : '');
    }
    else if (keyword === undefined) text = (text ?? '') + unescape(double ?? single);
    else if (keyword in QUOTES) text = (text ?? '') + QUOTES[keyword];
    else return null;
  }
  return text;
}

let create: (slot: GeneratedSlot) => any;

export function setGeneratedElement(factory: typeof create) {
  create = factory;
}

interface TypeSelector {
  /** Whether it matches in some state of the element and its ancestors. */
  accumulateChanges(node: unknown): boolean;
  ruleset: { declarations: { property: string; value: unknown }[] };
}

const generates = ({ property, value }: { property: string; value: unknown }) => property === 'content' && value !== 'none' && value !== 'normal';
const ruleCache = new WeakMap<object, { version: number; before: TypeSelector[]; after: TypeSelector[] }>();

function rulesFor(scope: any) {
  const version = scope.getSelectorsVersion();
  let rules = ruleCache.get(scope);
  if (rules?.version !== version) {
    const select = (slot: GeneratedSlot) => scope.getTypeSelectors(slot).filter((selector: TypeSelector) => selector.ruleset.declarations.some(generates));
    rules = { version, before: select('::before'), after: select('::after') };
    ruleCache.set(scope, rules);
  }
  return rules;
}

const applies = (rules: TypeSelector[], cssType: GeneratedSlot, parent: any) => rules.length > 0 && rules.some((selector) => selector.accumulateChanges({ cssType, parent }));

/** Gives an element the generated elements its stylesheet has rules for. Their own cascade then decides what shows. */
function syncGenerated(view: any) {
  const scope = view._styleScope;
  // Older core versions drop these rules.
  if (!scope?.getTypeSelectors || !view._hasGeneratedContent || view[isPlaceholder_]) return;
  const rules = rulesFor(scope);
  if (!view._before && applies(rules.before, '::before', view)) view._addGenerated('_before', create('::before'));
  if (!view._after && applies(rules.after, '::after', view)) view._addGenerated('_after', create('::after'));
}

const cssState = CssState.prototype as any;
const updateMatch = cssState.updateMatch;
cssState.updateMatch = function (this: any) {
  updateMatch.call(this);
  const view = this.viewRef.get();
  if (view?.[isMasonView_] && !view[generated_]) syncGenerated(view);
};

/** `*` and the like don't select generated elements: only rules that name them count. */
export function generatedScope(scope: any, slot: GeneratedSlot) {
  if (!scope?.getTypeSelectors) return scope;
  return Object.create(scope, {
    getSelectorsVersion: { value: () => scope.getSelectorsVersion() },
    matchSelectors: {
      value: (view: unknown) => {
        const match = scope.matchSelectors(view);
        if (match) {
          const named = new Set(scope.getTypeSelectors(slot));
          match.selectors = match.selectors.filter((selector: unknown) => named.has(selector));
        }
        return match;
      },
    },
  });
}
