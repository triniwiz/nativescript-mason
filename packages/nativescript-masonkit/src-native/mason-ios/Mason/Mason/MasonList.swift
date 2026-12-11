//
//  MasonList.swift
//  Mason
//
//  Created by Osei Fortune on 22/01/2026.
//

#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif



@objc(MasonList)
@objcMembers
public class MasonList: MasonViewBase,MasonEventTarget, MasonElement, MasonElementObjc, StyleChangeListener {
  
  public var delegate: MasonListDelegate?
  
#if canImport(UIKit)
  @objc(MasonListDelegate)
  public protocol MasonListDelegate {
    func list(_ list: UICollectionView, cellForItemAt indexPath: IndexPath) -> UICollectionViewCell
    func list(_ list: UICollectionView, willDisplay cell: UICollectionViewCell, forItemAt indexPath: IndexPath)
  }
  
  @objc(MasonListCell)
  @objcMembers
  public class MasonListCell: UICollectionViewCell {
    public var willMove: ((MasonListCell) -> Void)?
    public private(set) var view: MasonElement? = nil
    fileprivate var cachedSized: CGSize? = nil
    fileprivate var cachedWidth: CGFloat = 0
    private var appliedLayoutHash: Int = 0
    internal var index: IndexPath? = nil
    /// True while `view` is a static item, which the list owns and may show in another cell.
    internal var holdsStatic = false

    public static func initWithEmptyBackground() -> MasonListCell {
      let cell = MasonListCell()
      cell.backgroundColor = .clear
      return cell
    }

    /// Lets go of a static item, detaching it only if it is still in this cell.
    internal func releaseStatic() {
      if let old = view, old.uiView.superview === contentView {
        old.uiView.removeFromSuperview()
        old.node.setStretchRoot(false)
      }
      view = nil
      holdsStatic = false
    }

    /// Set or replace the root view for this cell.
    /// If replacing an existing view, the old view hierarchy is cleaned up.
    public func setView(_ newView: MasonElement?) {
      guard view !== newView else { return }
      if holdsStatic {
        releaseStatic()
      } else if let old = view {
        old.uiView.removeFromSuperview()
        old.node.setStretchRoot(false)
      }
      view = newView
      if let newView = newView {
        newView.node.setStretchRoot(true)
        contentView.addSubview(newView.uiView)
      }
    }
    
    public func setView(compat view: MasonElementObjc?){
      setView(view as? MasonElement)
    }

    public override func willMove(toSuperview newSuperview: UIView?) {
      willMove?(self)
    }

    public override func prepareForReuse() {
      super.prepareForReuse()

      cachedSized = nil
      cachedWidth = 0
      appliedLayoutHash = 0
      index = nil

      if holdsStatic {
        releaseStatic()
      } else if let view = view {
        // The row's owner keeps its subtree for the next bind; only its layout is stale.
        view.node.computedLayout = MasonLayout.empty
        view.setComputeCache(.init(width: -2, height: -2))

        // Reset MasonLi specific state
        if let li = view as? MasonLi {
          li.resetForRecycle()
        }
      }

      willMove = nil
    }
    
    internal var collectionView: UICollectionView? {
      get {
        return  superview as? UICollectionView
        ?? superview?.superview as? UICollectionView
      }
    }
    
    public override func preferredLayoutAttributesFitting(_ layoutAttributes: UICollectionViewLayoutAttributes) -> UICollectionViewLayoutAttributes {
      let attrs = super.preferredLayoutAttributesFitting(layoutAttributes)

      guard view != nil,
            let collectionView = collectionView,
            let masonList = collectionView.superview as? MasonList
      else {
        return attrs
      }

      let availableWidth = masonList.rowWidth(collectionView)
      guard availableWidth > 0 else { return attrs }

      // Set when the row was last laid out, including by the delegate's bind.
      if let cached = cachedSized, cachedWidth == availableWidth {
        attrs.size = cached
        return attrs
      }

      // Check list-level cache (survives cell recycling)
      if let idx = index?.item,
         masonList.sizeCacheWidth == availableWidth,
         let listCached = masonList.sizeCache[idx] {
        cachedSized = listCached
        cachedWidth = availableWidth
        attrs.size = listCached
        return attrs
      }

      if let size = masonList.measureRow(self, at: index?.item) {
        attrs.size = size
      }
      return attrs
    }
    
    public override func layoutSubviews() {
      super.layoutSubviews()

      guard let view = view else { return }

      let layout = view.node.computedLayout
      guard !layout.sizeIsEmpty else { return }

      let hash = layout.hashValue
      guard appliedLayoutHash != hash else { return }
      appliedLayoutHash = hash

      MasonElementHelpers.applyToView(view.node, layout)
    }
    
  }
#endif
  
  func onStyleChange(_ low: UInt64, _ high: UInt64) {
    MasonNode.invalidateDescendantTextViews(node, low, high)
  }
  
  
  struct Keys {
    static let COUNT = 0
    static let MULTI_TEMPLATE = 4
  }
  
  
  public override func draw(_ rect: CGRect) {

    let hasBackground = style.mBackground.color != nil || !style.mBackground.layers.isEmpty
    let hasBoxShadow = !style.boxShadows.isEmpty
    let hasBorder = style.mBorderRender.hasVisibleBorder || style.hasBorderImage

    // Early-out: skip all CoreGraphics work for plain views with no decoration
    guard hasBackground || hasBoxShadow || hasBorder else { return }

    guard let context = UIGraphicsGetCurrentContext() else {
      return
    }

    style.mBorderRender.resolve(for: bounds)
    let borderWidths = style.mBorderRender.cachedWidths
    let hasRadii = style.mBorderRender.hasRadii()

    // Outset shadows are handled by MasonShadowLayer

    // Block 1: Background with border-radius clip
    if hasBackground {
      let innerRect = bounds.inset(by: UIEdgeInsets(
        top: borderWidths.top,
        left: borderWidths.left,
        bottom: borderWidths.bottom,
        right: borderWidths.right
      ))

      context.saveGState()
      if hasRadii {
        let innerRadius = style.mBorderRender.radius.insetByBorderWidths(borderWidths)
        let innerPath = style.mBorderRender.getClipPath(rect: innerRect, radius: innerRadius)
        context.addPath(innerPath.cgPath)
        context.clip()
      }
      style.mBackground.draw(on: self, in: context, rect: innerRect)
      context.restoreGState()
    }

    // Inset box shadows (render on top of background)
    if hasBoxShadow {
      style.mBoxShadowRenderer.drawInsetShadows(in: context, rect: bounds, borderRenderer: style.mBorderRender)
    }

    if hasBorder {
      style.mBorderRender.draw(in: context, rect: bounds)
    }

    style.applyResolvedFilter(in: context, rect: bounds, view: self)
  }


  public let node: MasonNode
  public let mason: NSCMason

  public var uiView: UIView { self }
  
  public var style: MasonStyle {
    return node.style
  }
  
  /// Static items keyed by their position in the overall list.
  /// Positions not in this dictionary are virtual (recycled via delegate).
  public private(set) var staticItems: [Int: UIView] = [:]

  /// Backward-compat: flat array of static views (unpositioned).
  /// Setting this clears staticItems and assigns positions 0..<array.count.
  public var staticViews: [UIView] {
    get { return staticItems.keys.sorted().compactMap { staticItems[$0] } }
    set {
      staticItems.removeAll()
      for (i, item) in newValue.enumerated() {
        staticItems[i] = item
      }
    }
  }

  // List-level size cache keyed by item index — survives cell recycling
  var sizeCache: [Int: CGSize] = [:]
  var sizeCacheWidth: CGFloat = 0

  public lazy var values: NSMutableData = {
    guard let data = NSMutableData(length: 32) else {
      let data = NSMutableData()
      data.increaseLength(by: 32)
      return data
    }
    return data
  }()

  /// Virtual item count (set by user). Total count = staticItems.count + this value.
  public var count: Int {
    set {
      MasonStyle.setInt32(Keys.COUNT, Int32(newValue), values)
    }
    get {
      return staticItems.count + Int(values.bytes.advanced(by: Keys.COUNT).assumingMemoryBound(to: Int32.self).pointee)
    }
  }
  
  
#if canImport(UIKit)
  /// Made when the list first enters a window. A scroll view made before the app
  /// finishes launching never gets UIKit's delayed-touch dispatcher, and its first
  /// touch throws.
  private(set) var list: UICollectionView?
  private var cellClasses: [String: AnyClass] = [:]
  private var pendingScroll: (index: Int, animated: Bool)?

  private func makeList() -> UICollectionView {
    let layout = UICollectionViewFlowLayout()
    layout.scrollDirection = .vertical
    layout.minimumInteritemSpacing = 0
    layout.minimumLineSpacing = 0
    layout.sectionInset = .zero

    layout.estimatedItemSize = UICollectionViewFlowLayout.automaticSize
    layout.itemSize = UICollectionViewFlowLayout.automaticSize

    let collection = UICollectionView(frame: .zero, collectionViewLayout: layout)
    collection.delegate = self
    collection.dataSource = self
    collection.prefetchDataSource = self
    collection.backgroundColor = .clear
    for (identifier, cellClass) in cellClasses {
      collection.register(cellClass, forCellWithReuseIdentifier: identifier)
    }
    return collection
  }

  public override func didMoveToWindow() {
    super.didMoveToWindow()
    guard window != nil, list == nil else { return }
    let collection = makeList()
    list = collection
    addSubview(collection)
    setNeedsLayout()
  }

  public func register(cellClass: AnyClass?, forCellWithReuseIdentifier identifier: String ){
    guard let cellClass = cellClass else { return }
    cellClasses[identifier] = cellClass
    list?.register(cellClass, forCellWithReuseIdentifier: identifier)
  }

  /// Scrolls the item at `index` to the top.
  public func scrollToIndex(_ index: Int, animated: Bool) {
    guard let list = list else {
      pendingScroll = (index, animated)
      return
    }
    list.layoutIfNeeded()
    guard index >= 0, index < list.numberOfItems(inSection: 0) else { return }
    list.scrollToItem(at: IndexPath(item: index, section: 0), at: .top, animated: animated)
  }

  /// The width rows are laid out at, in points.
  internal func rowWidth(_ collection: UICollectionView) -> CGFloat {
    let sectionInset = (collection.collectionViewLayout as? UICollectionViewFlowLayout)?.sectionInset ?? .zero
    let contentInset = collection.adjustedContentInset
    return collection.bounds.width
      - contentInset.left - contentInset.right
      - sectionInset.left - sectionInset.right
  }

  /// Lays out `cell`'s row at the rows' width and records its size, in points.
  internal func measureRow(_ cell: MasonListCell, at index: Int?) -> CGSize? {
    guard let view = cell.view, let collection = list else { return nil }
    let width = rowWidth(collection)
    guard width > 0 else { return nil }

    let scale = NSCMason.scale
    // Computes and places the row's subtree, so layoutSubviews has a layout to apply.
    view.computeWithSize(Float(width) * scale, -2)

    let layout = view.node.computedLayout
    view.setComputeCache(CGSizeMake(CGFloat(layout.width), CGFloat(layout.height)))
    // The row spans the width; its height is the root's margin box.
    let height = layout.marginTop + layout.height + layout.marginBottom
    let size = CGSizeMake(width, CGFloat(height / scale).rounded(.up))
    cell.cachedSized = size
    cell.cachedWidth = width

    // Replaces the size an earlier bind kept for this index.
    if let index = index {
      if sizeCacheWidth != width {
        sizeCache.removeAll()
        sizeCacheWidth = width
      }
      sizeCache[index] = size
    }
    return size
  }

  /// Lays out the row the delegate just bound into `cell` for `index`. False
  /// when the list has no width yet.
  public func layoutCell(_ cell: MasonListCell, at index: Int) -> Bool {
    return measureRow(cell, at: index) != nil
  }
#else
  lazy var list: NSCollectionView = makeList()
  lazy var scrollView: NSScrollView = makeScrollView()
#endif
  
  public override func layoutSubviews() {
    super.layoutSubviews()
    style.updateShadowLayer(for: bounds)
    autoComputeIfRoot()
#if canImport(UIKit)
    if let list = list {
      list.frame = contentBox
      if let scroll = pendingScroll {
        pendingScroll = nil
        scrollToIndex(scroll.index, animated: scroll.animated)
      }
    }
#else
    scrollView.frame = contentBox
    syncListWidth()
#endif
  }
  
  
  /// Appends a static item at the end of the list (position = current count).
  public func addView(_ item: UIView) {
    let pos = count
    staticItems[pos] = item
  }

  /// Inserts a static item at the given position, shifting existing entries at >= index.
  public func addView(_ item: UIView, at index: Int) {
    // Shift existing static items at >= index
    for key in staticItems.keys.sorted().reversed() {
      if key >= index {
        staticItems[key + 1] = staticItems.removeValue(forKey: key)
      }
    }
    staticItems[index] = item
  }

  /// The rows' box: the bounds inside the list's computed padding.
  internal var contentBox: CGRect {
    let layout = node.computedLayout
    let scale = CGFloat(NSCMason.scale)
    let insets = UIEdgeInsets(
      top: CGFloat(layout.paddingTop) / scale, left: CGFloat(layout.paddingLeft) / scale,
      bottom: CGFloat(layout.paddingBottom) / scale, right: CGFloat(layout.paddingRight) / scale
    )
    return bounds.inset(by: insets)
  }

  /// Inserts `view` as the `childIndex`-th static item, or after every item when past the last one.
  public func insertStaticView(_ view: UIView, at childIndex: Int) {
    let keys = staticItems.keys.sorted()
    if childIndex >= 0 && childIndex < keys.count {
      addView(view, at: keys[childIndex])
    } else {
      staticItems[count] = view
    }
    reload()
  }

  /// Removes a static item; the items after it move up one position.
  public func removeStaticView(_ view: UIView) {
    guard let key = staticItems.first(where: { $0.value === view })?.key else { return }
    staticItems.removeValue(forKey: key)
    for k in staticItems.keys.sorted() where k > key {
      staticItems[k - 1] = staticItems.removeValue(forKey: k)
    }
    if view.superview != nil { view.removeFromSuperview() }
    reload()
  }

  public func reload(){
    sizeCache.removeAll()
#if canImport(UIKit)
    list?.reloadData()
#else
    list.reloadData()
#endif
    setNeedsLayout()
    layoutIfNeeded()
  }
  
  public var isOrdered: Bool = false
  
  init(mason doc: NSCMason) {
    node = doc.createNode()
    mason = doc
    super.init(frame: .zero)
    isOpaque = false
    setComputeCache(.init(width: -2, height: -2))
    computeCacheDirty = false
    node.view = self
    style.setStyleChangeListener(listener: self)
    // The UA `padding-inline-start: 40px` of <ul>/<ol>, as on Android.
    style.paddingLeft = .Points(40 * NSCMason.scale)
    register(cellClass: MasonListCell.self, forCellWithReuseIdentifier: "static")
#if !canImport(UIKit)
    addSubview(scrollView)
#endif
  }
  
  required init?(coder: NSCoder) {
    mason = NSCMason.shared
    node = NSCMason.shared.createNode()
    super.init(coder: coder)
  }
  
  
  public func invalidateSizeCache() {
    sizeCache.removeAll()
  }

  public func invalidateSizeCache(at index: Int) {
    sizeCache.removeValue(forKey: index)
  }

#if canImport(UIKit)
  public func collectionView(_ collectionView: UICollectionView, prefetchItemsAt indexPaths: [IndexPath]) {
    // No-op: prefetch data source enables UICollectionView's built-in
    // adaptive prefetching which smooths fling deceleration by batching
    // cell preparation ahead of the scroll position.
  }

  public func collectionView(_ collectionView: UICollectionView, numberOfItemsInSection section: Int) -> Int {
    return count
  }
  
  public func numberOfSections(in collectionView: UICollectionView) -> Int {
    return 1
  }
  
  public func collectionView(_ collectionView: UICollectionView, cellForItemAt indexPath: IndexPath) -> UICollectionViewCell {
    let index = indexPath.item

    // Static item at this position?
    if let staticItem = staticItems[index] {
      let cell = collectionView.dequeueReusableCell(withReuseIdentifier: "static", for: indexPath) as? MasonListCell ?? MasonListCell.initWithEmptyBackground()
      cell.setView(staticItem as? MasonElement)
      cell.holdsStatic = true
      if staticItem.superview !== cell.contentView { cell.contentView.addSubview(staticItem) }
      cell.index = indexPath
      // Bind marker state BEFORE preferredLayoutAttributesFitting sizes
      // the cell — otherwise markerWidth is 0 and no space is reserved.
      (staticItem as? MasonLi)?.bind(position: index, isOrdered: isOrdered)
      return cell
    }

    // Virtual item: delegate creates the cell
    let cell = delegate?.list(collectionView, cellForItemAt: indexPath) ?? MasonListCell.initWithEmptyBackground()
    if let cell = cell as? MasonListCell {
      cell.index = indexPath
      // Bind marker state before sizing (same reason as static path)
      if let li = cell.view as? MasonLi {
        li.bind(position: index, isOrdered: isOrdered)
      }
    }
    return cell
  }

  public func collectionView(_ collectionView: UICollectionView, willDisplay cell: UICollectionViewCell, forItemAt indexPath: IndexPath) {
    if let cell = cell as? MasonListCell {
      cell.index = indexPath

      // Bind MasonLi with position and ordered state
      if let li = cell.view as? MasonLi {
        li.bind(position: indexPath.item, isOrdered: isOrdered)
      }
    }

    // Only call delegate for virtual items
    if staticItems[indexPath.item] == nil {
      delegate?.list(collectionView, willDisplay: cell, forItemAt: indexPath)
    }
  }
  
#endif
}

#if canImport(UIKit)
extension MasonList: UICollectionViewDataSource, UICollectionViewDelegate, UICollectionViewDelegateFlowLayout, UICollectionViewDataSourcePrefetching {}
#endif
