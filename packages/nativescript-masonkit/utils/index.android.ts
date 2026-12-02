// declare const __non_webpack_require__;

import { ViewBase } from '../common';

type View = ViewBase & {
  _hasNativeView: boolean;
  _masonPtr: bigint;
  _masonNodePtr: bigint;
  _inBatch: boolean;
  ios: MasonUIView;
  android: org.nativescript.mason.masonkit.View & android.view.View & org.nativescript.mason.masonkit.Element;
  [style_]: Style;
  readonly _styleHelper: Style;
};

import type { Style } from '../style';
import { isMasonView_, style_ } from '../symbols';

export const enum FlexWrap {
  NoWrap = 0,

  Wrap = 1,

  WrapReverse = 2,

  Balance = 3,

  BalanceReverse = 4,
}

export const enum FlexDirection {
  Row = 0,

  Column = 1,

  RowReverse = 2,

  ColumnReverse = 3,
}

export const enum MasonDimensionCompatType {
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

export const enum PositionType {
  Static = 0,

  Relative = 1,

  Absolute = 2,

  Fixed = 3,

  Sticky = 4,
}

export const enum AlignContent {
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

export const enum AlignItems {
  Normal = -1,

  Start = 0,

  End = 1,

  Center = 2,

  Baseline = 3,

  Stretch = 4,

  FlexStart = 5,

  FlexEnd = 6,
}

export const enum AlignSelf {
  Normal = -1,

  Start = 0,

  End = 1,

  Center = 2,

  Baseline = 3,

  Stretch = 4,

  FlexStart = 5,

  FlexEnd = 6,
}

export const enum JustifyContent {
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

export const enum JustifyItems {
  Normal = -1,

  Start = 0,

  End = 1,

  Center = 2,

  Baseline = 3,

  Stretch = 4,

  FlexStart = 5,

  FlexEnd = 6,
}

export const enum JustifySelf {
  Normal = -1,

  Start = 0,

  End = 1,

  Center = 2,

  Baseline = 3,

  Stretch = 4,

  FlexStart = 5,

  FlexEnd = 6,
}

export function _forceStyleUpdate(instance: View) {
  if (!instance[isMasonView_]) {
    return;
  }

  if (instance[isMasonView_]) {
  }
}

export const enum Float {
  None = 0,

  Left = 1,

  Right = 2,
}

export const enum Clear {
  None = 0,

  Left = 1,

  Right = 2,

  Both = 3,
}
