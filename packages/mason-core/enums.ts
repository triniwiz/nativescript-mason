/** Platform-neutral numeric enum codes matching mason-core's binary style buffer. */

export enum OverflowEnum {
  Visible = 0,
  Hidden = 1,
  Scroll = 2,
}

export enum DisplayEnum {
  None = 0,
  Flex = 1,
  Grid = 2,
  Block = 3,
}

export enum GridAutoFlowEnum {
  Row = 0,
  Column = 1,
  RowDense = 2,
  ColumnDense = 3,
}

export enum FlexWrap {
  NoWrap = 0,
  Wrap = 1,
  WrapReverse = 2,
  Balance = 3,
  BalanceReverse = 4,
}

export enum FlexDirection {
  Row = 0,
  Column = 1,
  RowReverse = 2,
  ColumnReverse = 3,
}

export enum MasonDimensionCompatType {
  Auto = 0,
  Points = 1,
  Percent = 2,
  MinContent = 3,
  MaxContent = 4,
  FitContent = 5,
  FitContentPoints = 6,
  FitContentPercent = 7,
  Stretch = 8,
  Content = 9,
}

export enum PositionType {
  Static = 0,
  Relative = 1,
  Absolute = 2,
  Fixed = 3,
  Sticky = 4,
}

export enum AlignContent {
  Normal = -1,
  Start = 0,
  End = 1,
  Center = 2,
  Stretch = 3,
  SpaceBetween = 4,
  SpaceAround = 5,
  SpaceEvenly = 6,
  FlexStart = 7,
  FlexEnd = 8,
}

export enum AlignItems {
  Normal = -1,
  Start = 0,
  End = 1,
  Center = 2,
  Baseline = 3,
  Stretch = 4,
  FlexStart = 5,
  FlexEnd = 6,
}

export enum AlignSelf {
  Normal = -1,
  Start = 0,
  End = 1,
  Center = 2,
  Baseline = 3,
  Stretch = 4,
  FlexStart = 5,
  FlexEnd = 6,
}

export enum JustifyContent {
  Normal = -1,
  Start = 0,
  End = 1,
  Center = 2,
  Stretch = 3,
  SpaceBetween = 4,
  SpaceAround = 5,
  SpaceEvenly = 6,
  FlexStart = 7,
  FlexEnd = 8,
}

export enum JustifyItems {
  Normal = -1,
  Start = 0,
  End = 1,
  Center = 2,
  Baseline = 3,
  Stretch = 4,
  FlexStart = 5,
  FlexEnd = 6,
}

export enum JustifySelf {
  Normal = -1,
  Start = 0,
  End = 1,
  Center = 2,
  Baseline = 3,
  Stretch = 4,
  FlexStart = 5,
  FlexEnd = 6,
}

export enum Float {
  None = 0,
  Left = 1,
  Right = 2,
}

export enum Clear {
  None = 0,
  Left = 1,
  Right = 2,
  Both = 3,
}

// Aliases matching packages/nativescript-masonkit/utils/index.{windows,linux}.ts
export { OverflowEnum as Overflow, DisplayEnum as Display, GridAutoFlowEnum as GridAutoFlow };
