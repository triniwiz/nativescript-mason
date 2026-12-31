export {
  Overflow,
  Display,
  GridAutoFlow,
  FlexWrap,
  FlexDirection,
  MasonDimensionCompatType,
  AlignContent,
  AlignItems,
  AlignSelf,
  JustifyContent,
  JustifyItems,
  JustifySelf,
  Float,
  Clear,
} from '@triniwiz/mason-core/enums';

export enum PositionType {
  Static = 0,
  Relative = 1,
  Absolute = 2,
  Fixed = 3,
  Sticky = 4,
}

export function _forceStyleUpdate(_instance?: unknown): void {}
