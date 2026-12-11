import { ChangedData, CSSType, EventData, ItemEventData, ProxyViewContainer, StackLayout, Utils, View } from '@nativescript/core';
import { ListBase, staticIndexOf } from './common';
import { ViewBase, setMeasuredFromNative, setRootNativeViewFrame } from '../common';
import { isMasonView_, native_, style_ } from '../symbols';
import { Tree } from '../tree/index';
import { Style, flushStyleSyncs } from '../style';

const ITEMLOADING = ListBase.itemLoadingEvent;

@NativeClass()
class ListDelegateImpl extends NSObject implements MasonListDelegate {
  static ObjCProtocols = [MasonListDelegate];

  _owner: WeakRef<List>;

  static initWithOwner(owner: WeakRef<List>): ListDelegateImpl {
    const delegate = ListDelegateImpl.new() as ListDelegateImpl;
    delegate._owner = owner;
    return delegate;
  }

  listCellForItemAt(list: UICollectionView, indexPath: NSIndexPath): UICollectionViewCell {
    const owner = this._owner?.deref();
    if (!owner) {
      return MasonListCell.initWithEmptyBackground();
    }

    const index = indexPath.item;
    const template = owner._getItemTemplate(index);
    const templateIndex = owner._itemTemplatesInternal.indexOf(template);
    const identifier = `template-${templateIndex}`;

    const cell = list.dequeueReusableCellWithReuseIdentifierForIndexPath(identifier, indexPath) as MasonListCell;

    owner._prepareCell(cell, indexPath);

    return cell;
  }

  listWillDisplayForItemAt(list: UICollectionView, cell: UICollectionViewCell, indexPath: NSIndexPath): void {
    const owner = this._owner?.deref();
    if (!owner) {
      return;
    }

    if (owner.items && indexPath.item === owner.items.length - 1) {
      owner.notify({
        eventName: ListBase.loadMoreItemsEvent,
        object: owner,
      });
    }
  }
}

const listState_ = Symbol('[[listState]]');

export class List extends ListBase {
  readonly ordered: boolean;
  [style_];
  _inBatch = false;
  _preparingCell = false;
  private _map: Map<MasonListCell, View>;
  private _delegate: ListDelegateImpl;
  private _isDataDirty = false;
  [listState_];
  constructor(ordered: boolean = false) {
    super();
    this.ordered = ordered ?? false;
    this[isMasonView_] = true;
    this._map = new Map<MasonListCell, View>();
  }

  get _view() {
    if (!this[native_]) {
      const view = Tree.instance.createList() as MasonList;
      if (this.ordered) {
        view.isOrdered = true;
      }
      this[native_] = view as never;
      this[listState_] = new DataView(interop.bufferFromData(view.values));
      return view;
    }
    return this[native_] as never as MasonList;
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

  public _registerItemTemplates() {
    const view = this[native_] as any;
    if (!view) return;
    for (let i = 0; i < this._itemTemplatesInternal.length; i++) {
      view.registerWithCellClassForCellWithReuseIdentifier(MasonListCell.class(), `template-${i}`);
    }
  }

  initNativeView(): void {
    super.initNativeView();

    this._registerItemTemplates();

    this._delegate = ListDelegateImpl.initWithOwner(new WeakRef(this));
    this._view.delegate = this._delegate;
  }

  // The base class ignores core's frame.
  _setNativeViewFrame(nativeView: any, frame: CGRect): void {
    if (this.parent?.[isMasonView_]) {
      nativeView.frame = frame;
    } else {
      setRootNativeViewFrame(this, nativeView, frame);
    }
  }

  public onMeasure(widthMeasureSpec: number, heightMeasureSpec: number) {
    const nativeView = this._view;
    if (nativeView) {
      // @ts-ignore
      setMeasuredFromNative(this, nativeView.mason_measure(widthMeasureSpec, heightMeasureSpec, !this.parent?.[isMasonView_], false));
    }
  }

  disposeNativeView(): void {
    this._delegate = null;
    this._view.delegate = null;
    super.disposeNativeView();
  }

  onLoaded(): void {
    super.onLoaded();
    if (this._isDataDirty) {
      this.refresh();
    }
  }

  get _childrenCount(): number {
    return this._map.size + this.getChildrenCount();
  }

  /** Static children (added like any container's), then the views of the cells on screen. */
  public eachChildView(callback: (child: View) => boolean): void {
    super.eachChildView(callback as never);
    this._map.forEach((view) => {
      callback(view);
    });
  }

  public eachChild(callback: (child: any) => boolean): void {
    this.eachChildView(callback);
  }

  public _scrollToIndex(index: number, animated: boolean): void {
    if (this[native_]) this._view.scrollToIndexAnimated(index, animated);
  }

  public requestLayout(): void {
    if (!this._preparingCell) {
      super.requestLayout();
    }
  }

  // @ts-ignore
  public _addViewToNativeVisualTree(child: any): boolean {
    // Cell views are placed by their cell.
    if (this._preparingCell) return true;
    const native = child.ios ?? child.nativeViewProtected;
    if (!native) return false;
    this._view.insertStaticViewAt(native, staticIndexOf(this, child));
    return true;
  }

  // @ts-ignore
  public _removeViewFromNativeVisualTree(child: any): void {
    if (!this._preparingCell) {
      const native = child.ios ?? child.nativeViewProtected;
      if (native) this._view.removeStaticView(native);
    }
    super._removeViewFromNativeVisualTree(child);
  }

  private _layoutCell(cell: MasonListCell, cellView: View, index: number): void {
    if (!cellView) return;

    const masonElement = (cellView as any)._view;
    if (!masonElement) return;

    // A new row was styled this turn; its sync is still queued.
    flushStyleSyncs();

    if (!this._view.layoutCellAt(cell, index)) return;

    // @ts-ignore
    const layout = masonElement.node.computedLayout;
    const w = layout.width;
    const h = layout.height;

    if (w <= 0 || h <= 0) return;

    const wSpec = Utils.layout.makeMeasureSpec(w, Utils.layout.EXACTLY);
    const hSpec = Utils.layout.makeMeasureSpec(h, Utils.layout.EXACTLY);

    ViewBase.measureChild(this as never, cellView, wSpec, hSpec);
    // Placed as laid out, inside its margins; core's layoutChild would apply them again.
    const x = layout.x;
    const y = layout.y;
    cellView.layout(x, y, x + w, y + h);
  }

  public _prepareCell(cell: MasonListCell, indexPath: NSIndexPath): void {
    try {
      this._preparingCell = true;

      const index = indexPath.item;
      let view: View = cell['nsView'];
      const template = this._getItemTemplate(index);

      if (!view) {
        view = template.createView();
      }

      const args = <ItemEventData>{
        eventName: ITEMLOADING,
        object: this,
        index,
        android: undefined,
        ios: cell,
        view,
      };

      this.notify(args);

      view = args.view || this._getDefaultItemContent(index);

      if (view instanceof ProxyViewContainer) {
        const sp = new StackLayout();
        sp.addChild(view);
        view = sp;
      }

      if (!cell['nsView']) {
        cell['nsView'] = view;
      } else if (cell['nsView'] !== view) {
        this._removeContainer(cell);
        cell['nsView'] = view;
      }

      this._prepareItem(view, index);
      this._map.set(cell, view);

      if (view && !view.parent) {
        this._addView(view);
        const masonElement = (view as any)._view;
        if (masonElement) {
          cell.setViewWithCompat(masonElement);
        }
      }

      this._layoutCell(cell, view, index);

      // Set up willMove callback for cleanup
      cell.willMove = (c: MasonListCell) => {
        // When cell is removed from superview (newSuperview == nil),
        // willMove fires. Check if the cell still has a superview.
        // If not, clean up.
        const parent = c['nsView']?.parent;
        if (parent === this && !c.superview) {
          this._removeContainer(c);
        }
      };
    } finally {
      this._preparingCell = false;
    }
  }

  public _removeContainer(cell: MasonListCell): void {
    const view = cell['nsView'] as View;
    if (!view) {
      this._map.delete(cell);
      return;
    }

    if (view.parent) {
      if (!(view.parent instanceof List)) {
        this._removeView(view.parent);
      }

      const preparing = this._preparingCell;
      this._preparingCell = true;
      view.parent._removeView(view);
      this._preparingCell = preparing;
    }

    cell['nsView'] = null;
    this._map.delete(cell);
    this.notify(<EventData & { view: View }>{ eventName: ListBase.itemDisposedEvent, object: this, view });
  }

  private get _stateView(): DataView {
    return this[listState_];
  }

  public _onItemsChanged(args: ChangedData<any>): void {
    this.refresh();
  }

  private _writeItemsCount() {
    const view = this._view;
    this._stateView.setInt32(0, this.items ? this.items.length : 0, true);
    return view;
  }

  public _updateItemsCount() {
    this._writeItemsCount().reload();
  }

  public refresh(): void {
    if (this[native_]) {
      // Clear binding context for non-observable items
      this._map.forEach((view) => {
        if (view.bindingContext && !(view.bindingContext instanceof Object)) {
          view.bindingContext = null;
        }
      });

      if (this.isLoaded) {
        this._writeItemsCount().reload();
        this.requestLayout();
        this._isDataDirty = false;
      } else {
        this._isDataDirty = true;
      }
    }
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
