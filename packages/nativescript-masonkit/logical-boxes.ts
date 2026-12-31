import { unsetValue } from '@nativescript/core';
import { logicalSlotsOn, boxFlow } from '@triniwiz/mason-core/logical-boxes-math';
import { logicalBoxGroups } from './properties';
import type { LogicalBoxGroup } from './properties';
import { logicallySet_, remapLogicalBoxes_ } from './symbols';

export { logicalSlotsOn };

// Logical borders, corners and overflow (see properties.ts). Their painters read physical
// sides, so a Mason view writes each side the later of its physical and logical declarations,
// by the box's writing mode and direction, and writes them again when either changes.

interface LogicalBoxState {
  seq: number;
  // Per group: the write stamps of its physical slots then its logical ones, 0 for none.
  stamps: Map<LogicalBoxGroup, number[]>;
  // Per group: the physical slots last written from a logical value.
  fromLogical: Map<LogicalBoxGroup, boolean[]>;
  applying: boolean;
}

const logicalBoxes_ = Symbol('[[logicalBoxes]]');

/** Whether a rule, a style attribute or the app sets the property. */
function isDeclared(style: any, property: any): boolean {
  if (property.sourceKey) return !!style[property.sourceKey];
  return property.isSet ? property.isSet(style) : true;
}

function applyLogicalBoxGroup(view: any, group: LogicalBoxGroup, state: LogicalBoxState) {
  const stamps = state.stamps.get(group);
  if (!stamps) return;
  const count = group.physical.length;
  let last = state.fromLogical.get(group);
  if (!last) state.fromLogical.set(group, (last = new Array(count).fill(false)));
  const [writingMode, rtl] = boxFlow(view);
  const on = logicalSlotsOn(group.kind, writingMode, rtl);
  const owned: Set<string> = (view[logicallySet_] ??= new Set());
  state.applying = true;
  try {
    for (let slot = 0; slot < count; slot++) {
      const logical = on[slot];
      const fromLogical = stamps[count + logical] > stamps[slot];
      // A side neither kind ever moved keeps what its physical declaration wrote.
      if (!fromLogical && !last[slot]) continue;
      last[slot] = fromLogical;
      if (fromLogical) owned.add(group.physical[slot].name);
      else owned.delete(group.physical[slot].name);
      const property = fromLogical ? group.logical[logical] : group.physical[slot];
      const value = view.style[property.name];
      view[group.physical[slot].setNative](value == null || value === unsetValue ? group.initial : value);
    }
  } finally {
    state.applying = false;
  }
}

/**
 * Installs the logical longhands' setNative on `target` (a Mason view prototype), and wraps its
 * physical ones so a group with logical values is rewritten after each physical write.
 */
export function installLogicalBoxes(target: any) {
  for (const group of logicalBoxGroups) {
    const count = group.physical.length;
    group.physical.forEach((property, slot) => {
      const write = target[property.setNative];
      target[property.setNative] = function (this: any, value: unknown) {
        const state: LogicalBoxState | undefined = this[logicalBoxes_];
        const stamps = state && !state.applying ? state.stamps.get(group) : undefined;
        if (!stamps) return write?.call(this, value);
        stamps[slot] = isDeclared(this.style, property) ? ++state.seq : 0;
        write?.call(this, value);
        applyLogicalBoxGroup(this, group, state);
      };
    });
    group.logical.forEach((property, slot) => {
      target[property.setNative] = function (this: any, value: unknown) {
        if (!this._styleHelper) return;
        const state: LogicalBoxState = (this[logicalBoxes_] ??= { seq: 0, stamps: new Map(), fromLogical: new Map(), applying: false });
        let stamps = state.stamps.get(group);
        if (!stamps) state.stamps.set(group, (stamps = new Array(count * 2).fill(0)));
        stamps[count + slot] = value == null || value === unsetValue || value === property.defaultValue ? 0 : ++state.seq;
        applyLogicalBoxGroup(this, group, state);
      };
    });
  }

  // `deep` for writing-mode, which descendants inherit natively; NativeScript passes
  // direction, an inherited property, down to each of them itself.
  target[remapLogicalBoxes_] = function (this: any, deep = true) {
    const visit = (view: any) => {
      const state: LogicalBoxState | undefined = view[logicalBoxes_];
      if (state) for (const group of state.stamps.keys()) applyLogicalBoxGroup(view, group, state);
      if (!deep) return;
      view.eachChild?.((child: any) => {
        visit(child);
        return true;
      });
    };
    visit(this);
  };
}
