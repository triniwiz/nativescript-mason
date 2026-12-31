import type { ViewBase } from '../common';
import type { Style } from '../style';
import { isMasonView_, style_ } from '../symbols';

export {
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

export const enum PositionType {
  Static = 0,
  Relative = 1,
  Absolute = 2,
  Fixed = 3,
  Sticky = 4,
}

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

export function _forceStyleUpdate(instance: View) {
  if (!instance[isMasonView_]) {
    return;
  }

  if (instance[isMasonView_]) {
  }
}
