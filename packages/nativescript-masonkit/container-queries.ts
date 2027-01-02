import './core-host';
import { Application } from '@nativescript/core';
import { fromAstNode } from '@nativescript/core/ui/styling/css-selector';
import { CssState, StyleScope } from '@nativescript/core/ui/styling/style-scope';
import {
  CONTAINER,
  CQ,
  containerAnswersTo,
  flattenContainerRules,
  parseContainerQuery,
  resolveContainerUnits,
  type ContainerFeature,
  type ContainerQuery,
  type ContainerSize,
} from '@triniwiz/mason-core/container-query-engine';
import { offsetBox } from './geometry';
import { onContainersChanged } from './properties';
import { isVerticalMode } from './style';
import { isMasonView_ } from './symbols';

export { parseContainerQuery };

interface Declaration {
  property: string;
  value: unknown;
}

/** What a ruleset asks of containers. */
interface RuleInfo {
  queries: (ContainerQuery | null)[];
  /** The declarations with `cq*` units, by index. */
  units: Map<number, { property: string; value: string }> | null;
  resolved: Map<string, unknown>;
}

const info_ = Symbol('[[containerInfo]]');
const container_ = Symbol('[[container]]');
const uses_ = Symbol('[[containerUses]]');

function infoOf(ruleset: any): RuleInfo | null {
  let info: RuleInfo | null | undefined = ruleset[info_];
  if (info !== undefined) return info;
  info = null;
  const declarations: Declaration[] = ruleset.declarations;
  if (declarations?.some(({ property }) => property === CONTAINER || property.startsWith(CQ))) {
    const queries = declarations.filter(({ property }) => property === CONTAINER).map(({ value }) => parseContainerQuery(String(value)));
    ruleset.declarations = declarations.filter(({ property }) => property !== CONTAINER);
    const units = new Map<number, { property: string; value: string }>();
    ruleset.declarations.forEach(({ property, value }: Declaration, i: number) => {
      if (property.startsWith(CQ)) units.set(i, { property: property.slice(CQ.length), value: String(value) });
    });
    info = { queries, units: units.size ? units : null, resolved: new Map() };
  }
  ruleset[info_] = info;
  return info;
}

/** An element queried by others. */
class Container {
  size: ContainerSize | null = null;
  private vertical?: boolean;
  readonly users = new Set<any>();
  private readonly changed = () => measureSoon(this);

  constructor(readonly view: any) {
    view.on('layoutChanged', this.changed);
    measureSoon(this);
  }

  /** Whether the size is another than before. */
  update(): boolean {
    const { width, height, border, padding } = offsetBox(this.view);
    // Not laid out yet.
    if (!width && !height && !this.size) return false;
    const w = Math.max(0, width - border[1] - border[3] - padding[1] - padding[3]);
    const h = Math.max(0, height - border[0] - border[2] - padding[0] - padding[2]);
    const vertical = isVerticalMode(this.view._styleHelper?.writingMode);
    if (this.size?.width === w && this.size.height === h && this.vertical === vertical) return false;
    this.vertical = vertical;
    this.size = { width: w, height: h, inline: vertical ? h : w, block: vertical ? w : h };
    return true;
  }

  release(user: any) {
    this.users.delete(user);
    if (this.users.size) return;
    this.view.off('layoutChanged', this.changed);
    this.view[container_] = undefined;
  }
}

/** What an element's styles came from, to tell whether they still hold. */
interface Uses {
  containers: Set<Container>;
  answers: string;
}

const stale = new Set<Container>();
// Loaded elements with a rule that asks for a container.
const asking = new Set<any>();
let allStale = false;
let scheduled = false;

function schedule() {
  if (scheduled) return;
  scheduled = true;
  queueMicrotask(flush);
}

function measureSoon(container: Container) {
  stale.add(container);
  schedule();
}

function flush() {
  scheduled = false;
  if (allStale) {
    allStale = false;
    for (const view of [...asking]) refresh(view);
  }
  for (const container of [...stale]) {
    stale.delete(container);
    if (!container.users.size || !container.update()) continue;
    for (const view of [...container.users]) refresh(view);
  }
}

onContainersChanged(() => {
  if (!asking.size) return;
  allStale = true;
  schedule();
});

function containerFor(view: any, name: string | null, features: Set<ContainerFeature>, uses: Uses): Container | null {
  for (let at = view.parent; at; at = at.parent) {
    if (!at[isMasonView_] || !containerAnswersTo(at, name, features)) continue;
    const container: Container = (at[container_] ??= new Container(at));
    uses.containers.add(container);
    return container;
  }
  return null;
}

function holds(query: ContainerQuery | null, view: any, uses: Uses): boolean {
  if (!query) return false;
  const container = containerFor(view, query.name, query.features, uses);
  if (!container) return false;
  if (!query.features.size) return query.test(null as any, container.view) === true;
  return !!container.size && query.test(container.size, container.view) === true;
}

const RESOLVED_LIMIT = 32;

function resolvedSelector(selector: any, info: RuleInfo, view: any, uses: Uses): any {
  const values = new Map(
    [...info.units!].map(([i, { property, value }]) => [
      i,
      {
        property,
        value: resolveContainerUnits(value, view, (features) => containerFor(view, null, features, uses)?.size),
      },
    ]),
  );
  const key = [...values.values()].map(({ value }) => value).join(';') + (view[isMasonView_] ? '' : ' plain');
  uses.answers += key;
  let ruleset: any = info.resolved.get(key);
  if (!ruleset) {
    ruleset = Object.create(selector.ruleset);
    ruleset.declarations = selector.ruleset.declarations.flatMap((declaration: Declaration, i: number) => {
      const resolved = values.get(i);
      if (!resolved) return declaration;
      return fromAstNode({ type: 'rule', selectors: [], declarations: [{ type: 'declaration', ...resolved }] } as any).declarations;
    });
    if (info.resolved.size >= RESOLVED_LIMIT) info.resolved.clear();
    info.resolved.set(key, ruleset);
  }
  const resolved = Object.create(selector);
  Object.defineProperty(resolved, 'ruleset', { value: ruleset, writable: true });
  return resolved;
}

/** The selectors whose containers have the sizes they ask for. */
function answer(selectors: any[], view: any, uses: Uses): any[] {
  const active: any[] = [];
  for (const selector of selectors) {
    const info = infoOf(selector.ruleset);
    if (!info) {
      active.push(selector);
      continue;
    }
    const ok = info.queries.every((query) => holds(query, view, uses));
    uses.answers += ok ? '1' : '0';
    if (ok) active.push(info.units ? resolvedSelector(selector, info, view, uses) : selector);
  }
  return active;
}

function track(view: any, uses: Uses | null) {
  const before: Uses | undefined = view[uses_];
  view[uses_] = uses ?? undefined;
  if (uses) {
    asking.add(view);
    for (const container of uses.containers) container.users.add(view);
  } else asking.delete(view);
  if (before) for (const container of before.containers) if (!uses?.containers.has(container)) container.release(view);
}

function refresh(view: any) {
  const state = view._cssState;
  const before: Uses | undefined = view[uses_];
  if (!before || !state?._match) return;
  const uses: Uses = { containers: new Set(), answers: '' };
  answer(state._match.selectors, view, uses);
  if (uses.answers === before.answers) track(view, uses);
  else state.updateDynamicState();
}

const cssState = CssState.prototype as any;
const { updateMatch, updateDynamicState, onUnloaded } = cssState;

cssState.updateMatch = function (this: any) {
  updateMatch.call(this);
  this._asksContainers = !!this._match?.selectors?.some((selector: any) => infoOf(selector.ruleset));
};

cssState.updateDynamicState = function (this: any) {
  const view = this.viewRef.get();
  if (!view || !this._asksContainers) {
    if (view?.[uses_]) track(view, null);
    return updateDynamicState.call(this);
  }
  const match = this._match;
  const { selectors } = match;
  const uses: Uses = { containers: new Set(), answers: '' };
  match.selectors = answer(selectors, view, uses);
  track(view, uses);
  try {
    updateDynamicState.call(this);
  } finally {
    match.selectors = selectors;
  }
};

cssState.onUnloaded = function (this: any) {
  const view = this.viewRef.get();
  if (view?.[uses_]) track(view, null);
  onUnloaded.call(this);
};

// CSS that arrives as text at run time. What the bundler sees goes through container-loader.js.
const flattened = (css: unknown) => (typeof css === 'string' ? flattenContainerRules(css) : css);

const scope = StyleScope.prototype as any;
for (const name of ['setCss', 'appendCss']) {
  const add = scope[name];
  scope[name] = function (this: any, css: unknown, ...rest: unknown[]) {
    return add.call(this, flattened(css), ...rest);
  };
}

const application = Application as any;
const addCss = application?.addCss;
if (addCss) {
  application.addCss = function (this: any, css: unknown, ...rest: unknown[]) {
    return addCss.call(application, flattened(css), ...rest);
  };
}
