import { describe, expect, it, vi } from 'vitest';
import { getComputedStyle } from './computed-style';
import { generatedText } from './generated-content';
import { native_ } from './symbols';
import { Div, Img, Span } from './index.android';

// NativeScript's own WeakRef method.
(WeakRef.prototype as any).get ??= WeakRef.prototype.deref;

/** A scope holding `rules` ([slot, matches, declarations]), as core's StyleScope hands them out. */
function scopeWith(...rules: [string, (parent: any) => boolean, Record<string, unknown>][]) {
  const selectors = rules.map(([slot, matches, css]) => ({
    dynamic: false,
    specificity: 1,
    slot,
    accumulateChanges: (node: any) => node.cssType === slot && matches(node.parent),
    match: (node: any) => node.cssType === slot && matches(node.parent),
    ruleset: { declarations: Object.entries(css).map(([property, value]) => ({ property, value })), expandLateShorthands() {} },
  }));
  return {
    getSelectorsVersion: () => 1,
    getTypeSelectors: (slot: string) => selectors.filter((s) => s.slot === slot),
    matchSelectors: (view: any) => ({ selectors: selectors.filter((s) => s.accumulateChanges(view)), changeMap: new Map() }),
  };
}

const style = (view: any, scope: any) => {
  view._inheritStyleScope(scope);
  view._cssState.updateMatch();
};

describe('content', () => {
  it('reads strings, escapes, quotes and attributes', () => {
    expect(generatedText('"→ "', null)).toBe('→ ');
    expect(generatedText("''", null)).toBe('');
    expect(generatedText('"\\201C x\\a y\\"z"', null)).toBe('“x\ny"z');
    expect(generatedText('open-quote attr(data-name) close-quote', { 'data-name': 'Ann' })).toBe('“Ann”');
    expect(generatedText('attr(missing, "none") "!"', {})).toBe('none!');
    expect(generatedText('attr(missing, "say \\"hi\\"\\21")', {})).toBe('say "hi"!');
    expect(generatedText("attr(missing, 'it\\'s\\a ok')", {})).toBe("it's\nok");
    expect(generatedText('attr(data-raw, "fallback")', { 'data-raw': 'a\\nb' })).toBe('a\\nb');
    expect(generatedText("attr(missing, 'fallback')", {})).toBe('fallback');
    expect(generatedText('"★" / "starred"', null)).toBe('★');
  });

  it('generates nothing for none, normal and what it does not know', () => {
    for (const value of ['none', 'normal', '', undefined, 'counter(x)', 'url(a.png)', '"open']) expect(generatedText(value, null), String(value)).toBeNull();
  });
});

describe('::before and ::after', () => {
  const always = () => true;

  it('are made only for elements with a rule that sets content', () => {
    const scope = scopeWith(['::before', (p) => p.id === 'a', { content: '"x"' }], ['::after', always, { color: 'red' }]);
    const [a, b] = [new Div() as any, new Div() as any];
    a.id = 'a';
    style(a, scope);
    style(b, scope);
    expect(a._before.cssType).toBe('::before');
    expect([a._after, b._before, b._after]).toEqual([undefined, undefined, undefined]);
  });

  it('stay out of the child list but not out of core walks', () => {
    const div = new Div() as any;
    const child = new Span() as any;
    div.addChild(child);
    style(div, scopeWith(['::before', always, { content: '"x"' }], ['::after', always, { content: '"y"' }]));
    const walked: any[] = [];
    div.eachChild((view: any) => walked.push(view));
    expect(walked).toEqual([div._before, child, div._after]);
    expect(div.getChildrenCount()).toBe(1);
    expect(div.getChildAt(0)).toBe(child);
    expect(child.cssPseudoClasses.has('only-child')).toBe(true);
  });

  it('sit around the children natively', () => {
    const div = new Div() as any;
    style(div, scopeWith(['::before', always, { content: '"x"' }], ['::after', always, { content: '"y"' }]));
    const child = new Span() as any;
    div._children.push(child);
    child._isMasonChild = div._before._isMasonChild = div._after._isMasonChild = true;
    expect(div._nativeAttachIndex(div._before, -1).nativeIndex).toBe(0);
    expect(div._nativeAttachIndex(child, -1).nativeIndex).toBe(1);
    expect(div._nativeAttachIndex(div._after, -1).nativeIndex).toBe(2);
    expect(div._nativeEnd()).toBe(2);
  });

  it('are not made for replaced elements', () => {
    const img = new Img() as any;
    style(img, scopeWith(['::before', always, { content: '"x"' }]));
    expect(img._before).toBeUndefined();
  });

  it('ignore selectors that do not name them', () => {
    const div = new Div() as any;
    const scope = scopeWith(['::before', always, { content: '"x"' }]) as any;
    const universal = { ruleset: { declarations: [] } };
    const match = scope.matchSelectors;
    scope.matchSelectors = (view: any) => ({ ...match(view), selectors: [universal, ...match(view).selectors] });
    style(div, scope);
    expect(div._before._styleScope.matchSelectors(div._before).selectors).toHaveLength(1);
  });

  it('read through getComputedStyle and place or withdraw when content toggles', () => {
    const div = new Div() as any;
    expect(getComputedStyle(div, '::before').color).toBe('rgb(0, 0, 0)');
    const place = vi.spyOn(div, '_placeGenerated');
    style(div, scopeWith(['::before', always, { content: '"hi"' }]));
    div._before.style.color = 'rgb(10, 20, 30)';
    expect(getComputedStyle(div, '::before').color).toBe('rgb(10, 20, 30)');
    div._before[native_] = { setTextContent: vi.fn() };
    div._before._suspendNativeUpdatesCount = 0;
    div._before.style.content = '"hello"';
    expect(div._before[native_].setTextContent).toHaveBeenLastCalledWith('hello');
    expect(place).toHaveBeenLastCalledWith(div._before, true);
    div._before.style.content = 'none';
    expect(place).toHaveBeenLastCalledWith(div._before, false);
  });
});
