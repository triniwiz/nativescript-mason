import { createRequire } from 'node:module';
import { StyleScope } from '@nativescript/core/ui/styling/style-scope';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { parseContainerQuery } from './container-queries';
import { flattenContainerRules } from './container-rules';
import * as geometry from './geometry';
import { styleUnderTest } from '../../tools/testing/mason-test-kit/style-under-test';
import { Div } from './index.android';

// NativeScript's own WeakRef method.
(WeakRef.prototype as any).get ??= WeakRef.prototype.deref;

const tidy = (css: string) => css.replace(/\s+/g, ' ').trim();

describe('flattenContainerRules', () => {
  it('leaves other CSS as it is', () => {
    const css = '.a{color:red}\n@media (min-width: 1px) { .b { width: 1px } }';
    expect(flattenContainerRules(css)).toBe(css);
  });

  it('marks the rules inside, in place', () => {
    expect(tidy(flattenContainerRules('.a{x:y} @container card (width > 400px) { .b, .c:not(.d) { color: red } } .e{x:y}'))).toBe('.a{ x:y } .b, .c:not(.d) { --mason-container: card (width > 400px); color: red } .e{ x:y }');
  });

  it('nests with itself, @media and style rules', () => {
    expect(tidy(flattenContainerRules('@container (width>1px){@media print{@container a (height>1px){.b{x:y}}}}'))).toBe('@media print{.b{ --mason-container: (width>1px); --mason-container: a (height>1px); x:y }}');
    expect(tidy(flattenContainerRules('.a { x: y; @container (width > 1px) { z: w } v: u }'))).toBe('.a { x: y; v: u } .a{ --mason-container: (width > 1px); z: w }');
  });

  it('marks declarations with cq units, not strings or names', () => {
    expect(tidy(flattenContainerRules('.a { width: calc(50cqw - 2px); color: red } .b { x: my5cqwide }'))).toBe('.a { --mason-cq-width: calc(50cqw - 2px); color: red } .b { x: my5cqwide }');
  });

  it('ignores cq units inside quoted strings and comments', () => {
    const css = '.a { content: "50cqw"; color: red /* 20cqh */; width: 10/*c*/cqw; height: 25cqw }';
    expect(tidy(flattenContainerRules(css))).toBe('.a { content: "50cqw"; color: red /* 20cqh */; width: 10/*c*/cqw; --mason-cq-height: 25cqw }');
  });

  it('reads past strings, comments and escapes', () => {
    const css = '.a\\{b { content: "}@container {"; /* } */ x: y }';
    expect(tidy(flattenContainerRules(css))).toBe(tidy(css));
  });
});

describe('parseContainerQuery', () => {
  const size = { width: 400, height: 200, inline: 400, block: 200 };
  const matches = (text: string, at = size) => {
    const query = parseContainerQuery(text);
    return query && query.test(at, {});
  };

  it('reads names', () => {
    expect(parseContainerQuery('card (width > 1px)')?.name).toBe('card');
    expect(parseContainerQuery('(width > 1px)')?.name).toBeNull();
    expect(parseContainerQuery('not (width > 1px)')?.name).toBeNull();
    expect(parseContainerQuery('card')?.test(size, {})).toBe(true);
    expect(parseContainerQuery('not-card (width > 1px)')?.name).toBe('not-card');
    expect(parseContainerQuery('android (width > 1px)')?.name).toBe('android');
    for (const bad of ['none (width > 1px)', 'NONE (width > 1px)', 'none', 'and (width > 1px)', 'or (width > 1px)', 'not']) {
      expect(parseContainerQuery(bad), bad).toBeNull();
    }
  });

  it('compares', () => {
    for (const yes of ['(min-width: 400px)', '(max-width: 400px)', '(width = 400px)', '(width >= 25rem)', '(100px < width <= 400px)', '(500px > inline-size)', '(width: 400px)', '(height < 250px)', '(orientation: landscape)', '(aspect-ratio: 2 / 1)', '(min-aspect-ratio: 1)', '(width)', '(width > calc(300px + 5rem))']) expect(matches(yes), yes).toBe(true);
    for (const no of ['(min-width: 401px)', '(width < 400px)', '(400px < width < 500px)', '(orientation: portrait)', '(width: 1px)']) expect(matches(no), no).toBe(false);
  });

  it('compares with ratios that have a zero', () => {
    for (const yes of ['(min-aspect-ratio: 0)', '(min-aspect-ratio: 0 / 1)', '(max-aspect-ratio: 1 / 0)', '(max-aspect-ratio: 0 / 0)', '(aspect-ratio > 0)', '(aspect-ratio > .5)']) expect(matches(yes), yes).toBe(true);
    for (const no of ['(aspect-ratio: 0)', '(aspect-ratio: 0 / 1)', '(aspect-ratio: 1 / 0)', '(aspect-ratio: 0 / 0)', '(min-aspect-ratio: 1 / 0)']) {
      expect(matches(no), no).toBe(false);
      expect(matches(`not ${no}`), `not ${no}`).toBe(true);
    }
  });

  it('combines', () => {
    expect(matches('(width > 1px) and (height > 1px)')).toBe(true);
    expect(matches('(width > 1px) and (height > 300px)')).toBe(false);
    expect(matches('(width > 500px) or (height > 1px)')).toBe(true);
    expect(matches('not (width > 500px)')).toBe(true);
    expect(matches('((width > 500px) or (height > 1px)) and (not (width > 500px))')).toBe(true);
  });

  it('takes what it does not know as neither true nor false', () => {
    expect(matches('style(--x: 1)')).toBeUndefined();
    expect(matches('not style(--x: 1)')).toBeUndefined();
    expect(matches('style(--x: 1) or (width > 1px)')).toBe(true);
    expect(matches('(width > 1furlong)')).toBeUndefined();
    expect(matches('(orientation: diagonal)')).toBeUndefined();
    expect(matches('not (orientation: diagonal)')).toBeUndefined();
    expect(matches('(min-orientation: landscape)')).toBeUndefined();
    for (const badOrient of ['(orientation > 1px)', '(0px < orientation < 10px)', '(orientation = 2px)', '(orientation = landscape)']) {
      expect(matches(badOrient), badOrient).toBeUndefined();
    }
    for (const invalidRange of ['(100px < width > 200px)', '(100px = width < 200px)', '(100px < width = 200px)', '(100px = width = 200px)', '(200px > width < 100px)']) {
      expect(matches(invalidRange), invalidRange).toBeUndefined();
      expect(matches(`not ${invalidRange}`), `not ${invalidRange}`).toBeUndefined();
    }
    for (const invalidRatio of ['(aspect-ratio: .)', '(aspect-ratio: 1.2.3)', '(aspect-ratio: 1 / .)', '(aspect-ratio: 1.)', '(min-aspect-ratio: -1)', '(aspect-ratio: 1 / -1)']) {
      expect(matches(invalidRatio), invalidRatio).toBeUndefined();
      expect(matches(`not ${invalidRatio}`), `not ${invalidRatio}`).toBeUndefined();
    }
    for (const bad of ['(width > 1px) and (height > 1px) or (width > 2px)', '(width > 1px', '(width > 1px) and']) expect(matches(bad), bad).toBeNull();
  });
});

describe('container queries', () => {
  const sizes = new Map<any, [number, number]>();
  const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

  beforeEach(() => {
    sizes.clear();
    vi.spyOn(geometry, 'offsetBox').mockImplementation((view: any) => {
      const [width, height] = sizes.get(view) ?? [0, 0];
      return { left: 0, top: 0, width, height, border: [1, 1, 1, 1], padding: [4, 4, 4, 4] };
    });
  });

  /** `outer` around `inner`, both with the class of their name. */
  function tree(css: string) {
    const scope = new StyleScope();
    scope.setCss(css);
    const [outer, inner] = [new Div() as any, new Div() as any];
    for (const view of [outer, inner]) Object.defineProperty(view, '_styleHelper', { value: styleUnderTest().style });
    outer.className = 'outer';
    inner.className = 'inner';
    inner.parent = outer;
    const load = (view: any) => {
      view._inheritStyleScope(scope);
      view._cssState.updateMatch();
      view._cssState.updateDynamicState();
    };
    load(outer);
    load(inner);
    const resize = async (width: number, height = 100) => {
      sizes.set(outer, [width + 10, height + 10]);
      outer.notify({ eventName: 'layoutChanged', object: outer });
      await settle();
    };
    return { outer, inner, load, resize };
  }

  it('follow the content box of the nearest container', async () => {
    const { inner, resize } = tree('.outer { container-type: inline-size } .inner { order: 1 } @container (width >= 300px) { .inner { order: 2 } } @container (width > 500px) { .inner { order: 3 } }');
    expect(inner.style.order).toBe(1);
    await resize(300);
    expect(inner.style.order).toBe(2);
    await resize(501);
    expect(inner.style.order).toBe(3);
    await resize(299);
    expect(inner.style.order).toBe(1);
  });

  it('restyle only what changed', async () => {
    const { inner, resize } = tree('.outer { container-type: inline-size } @container (width >= 300px) { .inner { order: 2 } }');
    await resize(300);
    const update = vi.spyOn(inner._cssState, 'setPropertyValues');
    await resize(400);
    expect(update).not.toHaveBeenCalled();
    await resize(200);
    expect(update).toHaveBeenCalledTimes(1);
  });

  it('need the right type and name', async () => {
    const css = (type: string) => `.outer { container: card / ${type} } @container card (height > 50px) { .inner { order: 1 } } @container other (width > 1px) { .inner { flex-grow: 4 } } @container card { .inner { flex-shrink: 5 } }`;
    const narrow = tree(css('inline-size'));
    await narrow.resize(300);
    expect([narrow.inner.style.order, narrow.inner.style.flexGrow, narrow.inner.style.flexShrink]).toEqual([0, 0, 5]);
    const both = tree(css('size'));
    await both.resize(300);
    expect(both.inner.style.order).toBe(1);
  });

  it('notice a container that starts being one', async () => {
    const { outer, inner, resize } = tree('@container (width >= 300px) { .inner { order: 2 } }');
    await resize(300);
    expect(inner.style.order).toBe(0);
    outer.style.containerType = 'inline-size';
    await settle();
    expect(inner.style.order).toBe(2);
    outer.style.containerType = 'normal';
    await settle();
    expect(inner.style.order).toBe(0);
  });

  it('resolve cq units, shorthands included', async () => {
    const { inner, resize } = tree('.outer { container-type: size } .inner { letter-spacing: 1cqw; padding: 2cqh 10cqmax; order: 1 }');
    await resize(200, 50);
    expect(inner.style.letterSpacing).toBe(2);
    expect([inner.style.paddingTop.css, inner.style.paddingLeft.css]).toEqual(['1px', '20px']);
    await resize(400, 50);
    expect(inner.style.letterSpacing).toBe(4);
    expect(inner.style.paddingLeft.css).toBe('40px');
  });

  it('let go of the container with the element', async () => {
    const { outer, inner, resize } = tree('.outer { container-type: inline-size } @container (width >= 300px) { .inner { order: 2 } }');
    await resize(300);
    expect(outer.hasListeners('layoutChanged')).toBe(true);
    inner._cssState.onUnloaded();
    expect(outer.hasListeners('layoutChanged')).toBe(false);
  });

  it('re-evaluates inline-size when writingMode flips without physical size change', async () => {
    const { outer, inner, resize } = tree('.outer { container-type: size } .inner { order: 1 } @container (inline-size >= 300px) { .inner { order: 2 } }');
    await resize(400, 150);
    expect(inner.style.order).toBe(2);
    outer._styleHelper.writingMode = 'vertical-rl';
    await resize(400, 150);
    expect(inner.style.order).toBe(1);
    outer._styleHelper.writingMode = 'horizontal-tb';
    await resize(400, 150);
    expect(inner.style.order).toBe(2);

    const sq = tree('.outer { container-type: inline-size } .inner { order: 1 } @container (width >= 300px) { .inner { order: 2 } }');
    await sq.resize(400, 400);
    expect(sq.inner.style.order).toBe(2);
    sq.outer._styleHelper.writingMode = 'vertical-rl';
    await sq.resize(400, 400);
    expect(sq.inner.style.order).toBe(1);
  });

  it('never matches reserved container name none', async () => {
    const { inner, resize } = tree('.outer { container-type: inline-size } @container none (width >= 100px) { .inner { order: 2 } }');
    await resize(300);
    expect(inner.style.order).toBe(0);
  });
});

describe('the bundler', () => {
  const require = createRequire(import.meta.url);

  it('rewrites the CSS before it is parsed', () => {
    const uses = new Map<string, any>([['css2json-loader', {}]]);
    const rule = {
      uses,
      use: (name: string) => {
        const use: any = { loader: (path: string) => ((use.path = path), use), after: (other: string) => ((use.afterLoader = other), use), tap: () => use };
        uses.set(name, use);
        return use;
      },
    };
    const config = { entry: () => ({ values: () => [], clear() {}, add() {} }), plugins: { has: () => false }, module: { rules: { has: (name: string) => name === 'css' }, rule: () => rule } };
    require('./nativescript.webpack.js')({ Utils: { platform: { getEntryPath: () => '/app.ts', getPlatformName: () => 'android' } }, chainWebpack: (fn: (c: unknown) => void) => fn(config) });
    const { path, afterLoader } = uses.get('masonkit-container-loader');
    expect(afterLoader).toBe('css2json-loader');
    const callback = vi.fn();
    require(path).call({ callback }, '@container (width > 1px) { .a { x: y } }', 'map');
    expect(callback).toHaveBeenCalledWith(null, ' .a { --mason-container: (width > 1px); x: y } ', 'map');
  });
});
