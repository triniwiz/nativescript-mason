import { CSSType, EventData, ItemEventData, ProxyViewContainer, StackLayout, Utils, View } from '@nativescript/core';
import { ListBase, staticIndexOf } from './common';
import { isMasonView_, native_, style_ } from '../symbols';
import { Tree } from '../tree';
import { Style } from '../style';

@NativeClass()
@Interfaces([org.nativescript.mason.masonkit.ListView.Listener])
class Listener extends java.lang.Object implements org.nativescript.mason.masonkit.ListView.Listener {
  _owner: WeakRef<List>;
  constructor() {
    super();
    return global.__native(this);
  }
  static fromOwner(owner: List) {
    const listener = new Listener();
    listener._owner = new WeakRef(owner);
    return listener;
  }
  public getItemViewType(index: number): number {
    const owner = this._owner.get();
    if (owner) {
      const template = owner._getItemTemplate(index);
      return owner._itemTemplatesInternal.indexOf(template);
    }
    return 0;
  }
  public onCreate(type: number): android.view.View {
    const owner = this._owner.get();
    if (!owner) {
      return new org.nativescript.mason.masonkit.ListView.ItemContainer(Utils.android.getApplicationContext());
    }
    const template = owner._itemTemplatesInternal[type] ?? owner._itemTemplatesInternal[0];
    const view = template.createView();
    const container = new org.nativescript.mason.masonkit.ListView.ItemContainer(owner._context);
    owner._containers.add(container);
    // Without a view the row is rendered on itemLoading.
    if (view) {
      const cell = owner._adoptCell(view);
      container.setContent(cell.nativeViewProtected);
      container[cellView_] = cell;
    }
    return container;
  }
  public onBind(holder: org.nativescript.mason.masonkit.ListView.Holder, index: number): void {
    const owner = this._owner.get();
    if (!owner) return;
    const native = holder.getView();
    const holderView: View = native?.[cellView_];
    const args = <ItemEventData>{
      eventName: ListBase.itemLoadingEvent,
      object: owner,
      android: holder,
      ios: undefined,
      index,
      view: holderView,
    };

    owner.notify(args);

    let view = holderView;
    if (native instanceof org.nativescript.mason.masonkit.ListView.ItemContainer) {
      const next = args.view || holderView || owner._getDefaultItemContent(index);
      if (next !== holderView) {
        if (holderView) owner._releaseCell(holderView);
        view = owner._adoptCell(next);
        native.setContent(view.nativeViewProtected);
        native[cellView_] = view;
      }
    }

    if (view) {
      owner._prepareItem(view, index);
    }

    if (owner.items && index === owner.items.length - 1) {
      owner.notify({ eventName: ListBase.loadMoreItemsEvent, object: owner });
    }
  }
  public onDiscard(holder: org.nativescript.mason.masonkit.ListView.Holder): void {
    const owner = this._owner.get();
    if (!owner) return;
    const native = holder.getView();
    const view: View = native?.[cellView_];
    owner._containers.delete(native as never);
    if (view) owner._releaseCell(view);
  }
}

const listState_ = Symbol('[[listState]]');
const cellView_ = Symbol('[[cellView]]');

export class List extends ListBase {
  readonly ordered: boolean;
  [style_];
  _inBatch = false;
  [listState_];
  _cells = new Set<View>();
  _containers = new Set<org.nativescript.mason.masonkit.ListView.ItemContainer>();
  private _adoptingCell = false;
  constructor(ordered: boolean = false) {
    super();
    this.ordered = ordered ?? false;
    this[isMasonView_] = true;
  }

  get _view() {
    if (!this[native_]) {
      const context = Utils.android.getCurrentActivity() || Utils.android.getApplicationContext();
      const view = Tree.instance.createList(context) as org.nativescript.mason.masonkit.ListView;
      if (this.ordered) {
        view.setOrdered(true);
      }
      this[listState_] = new DataView((<any>ArrayBuffer).from(view.getValues()));
      this[native_] = view as never;
      return view;
    }
    return this[native_] as never as org.nativescript.mason.masonkit.ListView;
  }

  get _styleHelper() {
    if (this[style_] === undefined) {
      this[style_] = Style.fromView(this as never, this._view);
    }
    return this[style_];
  }

  createNativeView(): Object {
    return this._view;
  }

  initNativeView(): void {
    super.initNativeView();
    const listener = Listener.fromOwner(this);
    this._view.setListener(listener);
  }

  /** A logical child the recycler places. */
  _adoptCell(view: View): View {
    if (view instanceof ProxyViewContainer) {
      const sp = new StackLayout();
      sp.addChild(view);
      view = sp;
    }
    if (view.parent !== this) {
      this._adoptingCell = true;
      try {
        this._addView(view);
      } finally {
        this._adoptingCell = false;
      }
    }
    this._cells.add(view);
    return view;
  }

  _releaseCell(view: View): void {
    if (!this._cells.delete(view)) return;
    if (view.parent === this) {
      this._adoptingCell = true;
      try {
        this._removeView(view);
      } finally {
        this._adoptingCell = false;
      }
    }
    this.notify(<EventData & { view: View }>{ eventName: ListBase.itemDisposedEvent, object: this, view });
  }

  get _childrenCount(): number {
    return this._cells.size + this.getChildrenCount();
  }

  public eachChildView(callback: (child: View) => boolean): void {
    super.eachChildView(callback as never);
    this._cells.forEach((view) => {
      callback(view);
    });
  }

  public eachChild(callback: (child: any) => boolean): void {
    this.eachChildView(callback);
  }

  public _scrollToIndex(index: number, animated: boolean): void {
    if (this[native_]) this._view.scrollToIndex(index, animated);
  }

  disposeNativeView(): void {
    if (this[native_]) this._view.setListener(null);
    for (const view of Array.from(this._cells)) this._releaseCell(view);
    this._containers.clear();
    super.disposeNativeView();
  }

  // @ts-ignore
  public _addViewToNativeVisualTree(child: any): boolean {
    // The recycler places rows.
    if (this._adoptingCell) return true;
    const native = child.nativeViewProtected ?? child.android;
    if (!native) return false;
    this._view.insertStaticView(native, staticIndexOf(this, child));
    return true;
  }

  // @ts-ignore
  public _removeViewFromNativeVisualTree(child: any): void {
    const native = child.nativeViewProtected ?? child.android;
    if (native && !this._adoptingCell) this._view.removeStaticView(native);
    super._removeViewFromNativeVisualTree(child);
  }

  private get _stateView(): DataView {
    return this[listState_];
  }

  public _updateItemsCount() {
    const view = this._view;
    this._stateView.setInt32(0, this.items ? this.items.length : 0, true);
    view.notifyDataSetChanged();
  }

  public refresh(): void {
    if (this[native_]) this._updateItemsCount();
  }
}

@CSSType('ul')
export class UnorderedList extends List {
  constructor() {
    super(false);
  }
}

@CSSType('ol')
export class OrderedList extends List {
  constructor() {
    super(true);
  }
}
