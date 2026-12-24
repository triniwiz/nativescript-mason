import { CSSType } from '@nativescript/core';
import { Tree } from '../tree';
import { native_ } from '../symbols';
import { DesktopList } from './desktop-list';

class ListView extends DesktopList {
  protected get _ordered() {
    return false;
  }

  get _view(): NativeScript.Mason.List {
    if (!this[native_]) {
      this[native_] = Tree.instance.createList(this._ordered) as never;
    }
    return this[native_] as never as NativeScript.Mason.List;
  }

  // @ts-ignore
  get windows() {
    return this._view;
  }
}

@CSSType('ul')
export class UnorderedList extends ListView {}

@CSSType('ol')
export class OrderedList extends ListView {
  protected get _ordered() {
    return true;
  }
}
