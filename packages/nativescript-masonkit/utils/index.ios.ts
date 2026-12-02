import { ViewBase } from '../common';

type View = ViewBase & {
  _hasNativeView: boolean;
  _masonPtr: bigint;
  _masonNodePtr: bigint;
  _inBatch: boolean;
  ios: MasonUIView;
  android: org.nativescript.mason.masonkit.View;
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

// if (__ANDROID__) {
//   try {
//     java.lang.System.loadLibrary('masonnative');
//     __non_webpack_require__('system_lib://libmasonnativev8.so');
//     UseV8Module = true;
//   } catch (error) {
//     console.warn('Failed to enable on FastAPI');
//   }
// }

// if (__APPLE__) {
//   NSCMason.alwaysEnable = true;
//   if (!UseV8Module) {
//     try {
//       const installer = MasonV8Module.new();
//       installer.install();
//       UseV8Module = true;
//     } catch (error) {
//       console.warn('Failed to enable on FastAPI');
//     }
//   }
// }

let sharedMason = null;

function getStyle(instance: View): MasonStyle {
  const nativeView = instance?.ios;

  if (instance[isMasonView_]) {
    // @ts-ignore
    return nativeView.node.style as MasonStyle;
  }

  if (!sharedMason) {
    sharedMason = NSCMason.shared;
  }
  return sharedMason.nodeForView(nativeView as never, true).style;
}

export function _forceStyleUpdate(instance: View) {
  if (!instance._hasNativeView) {
    return;
  }

  // if (__ANDROID__) {
  // }

  // if (__APPLE__) {
  //   (instance.ios as MasonUIView).node.style.updateNativeStyle();
  // }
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
