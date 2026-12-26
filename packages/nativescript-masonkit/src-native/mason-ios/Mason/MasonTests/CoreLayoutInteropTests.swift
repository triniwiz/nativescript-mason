//
//  CoreLayoutInteropTests.swift
//  MasonTests
//
//  A Mason root hosting a foreign (non-Mason) container, itself hosting a
//  Mason child added as a plain UIView subview rather than through Mason's
//  node tree — that child is its own root, measured from inside the foreign
//  container's own layout while the outer tree's compute holds Rust's lock.
//

import XCTest
@testable import Mason

/// Forces its child to resolve its own layout before reading its size,
/// simulating a core NativeScript layout container.
private final class ForeignSizingContainer: UIView {
  weak var masonChild: UIView?
  private(set) var sizeThatFitsCallCount = 0

  override func sizeThatFits(_ size: CGSize) -> CGSize {
    sizeThatFitsCallCount += 1
    masonChild?.setNeedsLayout()
    masonChild?.layoutIfNeeded()
    return masonChild?.bounds.size ?? .zero
  }
}

final class CoreLayoutInteropTests: XCTestCase {

  private var mason: NSCMason!

  override func setUpWithError() throws {
    mason = NSCMason.shared
  }

  override func tearDownWithError() throws {
    mason = nil
  }

  func test_droppedForeignViewReleasesItsNodeAndEngine() {
    weak var releasedView: UIView?
    weak var releasedNode: MasonNode?
    weak var releasedMason: NSCMason?
    autoreleasepool {
      let engine = NSCMason()
      let view = UIView()
      releasedMason = engine
      releasedView = view
      releasedNode = engine.nodeForView(view)
    }
    XCTAssertNil(releasedView, "the engine must not keep a foreign view alive")
    XCTAssertNil(releasedNode)
    XCTAssertNil(releasedMason, "foreign nodes must not form an engine retain cycle")
  }

  func test_removedForeignViewAndNodeAreReleased() {
    let root = MasonUIView(mason: mason)
    weak var releasedView: UIView?
    weak var releasedNode: MasonNode?
    autoreleasepool {
      let child = UIView()
      root.addView(child)
      releasedView = child
      releasedNode = mason.nodeForView(child)
      root.removeView(child)
    }
    XCTAssertNil(releasedView)
    XCTAssertNil(releasedNode)
    XCTAssertTrue(root.node.children.isEmpty)
  }

  func test_clearingAnEngineOnlyReleasesItsOwnForeignNodes() {
    let engine = NSCMason()
    let otherEngine = NSCMason()
    let view = UIView()
    weak var previous = engine.nodeForView(view)
    let otherNode = otherEngine.nodeForView(view)
    engine.clear()
    XCTAssertNil(previous)
    XCTAssertTrue(otherEngine.nodeForView(view) === otherNode)
    XCTAssertNotNil(engine.nodeForView(view).nativePtr)
  }

  /// A Mason root's compute must not deadlock when measuring a foreign leaf
  /// whose `sizeThatFits` forces layout on a nested Mason root. If this
  /// regresses, this test never returns.
  func test_nestedMasonRootInsideForeignContainerDoesNotDeadlockDuringOuterCompute() {
    let root = MasonUIView(mason: mason)
    root.frame = CGRect(x: 0, y: 0, width: 300, height: 300)

    let container = ForeignSizingContainer(frame: CGRect(x: 0, y: 0, width: 300, height: 100))

    let nested = MasonUIView(mason: mason)
    nested.setSize(120, 60)
    container.addSubview(nested)
    container.masonChild = nested

    root.addView(container)

    // Would hang forever pre-fix: measuring `container` forces `nested`
    // through a second, reentrant compute call on the same thread.
    root.computeWithSize(300, 300)

    XCTAssertGreaterThan(
      container.sizeThatFitsCallCount, 0,
      "outer compute should have measured the foreign container"
    )

    // The nested root's compute was deferred — let the posted main-queue
    // work run, across however many follow-up passes get scheduled.
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))

    XCTAssertGreaterThan(
      nested.frame.width, 0,
      "nested Mason root should end up with a real computed size after the deferred pass runs"
    )
    XCTAssertGreaterThan(
      nested.frame.height, 0,
      "nested Mason root should end up with a real computed size after the deferred pass runs"
    )
  }

  /// A root its host measured and placed at y = 62, holding a flex column of two boxes.
  private func makePlacedRoot() -> (window: UIWindow, page: UIView, root: MasonUIView, flex: MasonUIView) {
    let scale = NSCMason.scale
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 300, height: 600))
    let page = UIView(frame: window.bounds)
    let root = MasonUIView(mason: mason)
    root.display = .Block
    let flex = MasonUIView(mason: mason)
    flex.display = .Flex
    flex.flexDirection = .Column
    for _ in 0..<2 {
      let child = MasonUIView(mason: mason)
      child.setSizeHeight(50 * scale, 1)
      flex.addView(child)
    }
    root.addView(flex)
    page.addSubview(root)
    window.addSubview(page)
    window.isHidden = false

    _ = root.measure(spec(300 * CGFloat(scale), 1), spec(500 * CGFloat(scale), 1), root: true, viewport: false)
    root.frame = CGRect(x: 0, y: 62, width: 300, height: 500)
    window.layoutIfNeeded()
    RunLoop.main.run(until: Date().addingTimeInterval(0.05))
    return (window, page, root, flex)
  }

  /// The host owns a root's frame: a pass run while its page is covered must not move or shrink it.
  func test_removingAChildOffWindowKeepsThePlacedRootsFrame() {
    let (window, page, root, flex) = makePlacedRoot()
    let placed = CGRect(x: 0, y: 62, width: 300, height: 500)
    XCTAssertEqual(root.frame, placed)

    page.removeFromSuperview()
    flex.removeView(flex.subviews[1])
    RunLoop.main.run(until: Date().addingTimeInterval(0.1))
    XCTAssertEqual(root.frame, placed)
    XCTAssertEqual(flex.frame.height, 50, accuracy: 0.5, "the content still lays out")

    window.addSubview(page)
    window.layoutIfNeeded()
    RunLoop.main.run(until: Date().addingTimeInterval(0.05))
    XCTAssertEqual(root.frame, placed)
    XCTAssertEqual(flex.frame.height, 50, accuracy: 0.5)
  }

  /// Same with a transform, where `frame` can't be written back.
  func test_offWindowPassKeepsATransformedRootInPlace() {
    let (_, page, root, flex) = makePlacedRoot()
    root.transform = CGAffineTransform(rotationAngle: .pi / 6)
    let center = root.center
    let size = root.bounds.size

    page.removeFromSuperview()
    flex.removeView(flex.subviews[1])
    RunLoop.main.run(until: Date().addingTimeInterval(0.1))
    XCTAssertEqual(root.center, center)
    XCTAssertEqual(root.bounds.size, size)
  }

  private func spec(_ size: CGFloat, _ mode: Int) -> Int {
    (Int(size) & 0x3FFF_FFFF) | (mode << 30)
  }

  private func unpack(_ packed: Double) -> CGSize {
    let width = (packed / 16_777_216).rounded(.down)
    return CGSize(width: width, height: packed - width * 16_777_216)
  }

  /// A host bounding only the width still bounds it; only the open axis is max-content.
  func test_rootMeasureKeepsEachBoundedAxis() {
    let scale = CGFloat(NSCMason.scale)
    let root = MasonUIView(mason: mason)
    root.display = .Block
    let child = MasonUIView(mason: mason)
    child.display = .Block
    child.setSizeHeight(50 * NSCMason.scale, 1)
    root.addView(child)

    let size = unpack(root.measure(spec(300 * scale, 1), spec(0, 0), root: true, viewport: false))
    XCTAssertEqual(size, CGSize(width: (300 * scale).rounded(), height: (50 * scale).rounded()))
  }

  /// A scroll viewport is clamped to the bounded axis only.
  func test_rootMeasureClampsAViewportOnBoundedAxes() {
    let scale = CGFloat(NSCMason.scale)
    let root = MasonUIView(mason: mason)
    root.display = .Block
    let child = MasonUIView(mason: mason)
    child.setSize(400 * NSCMason.scale, 500 * NSCMason.scale)
    root.addView(child)

    let size = unpack(root.measure(spec(200 * scale, 2), spec(0, 0), root: true, viewport: true))
    XCTAssertEqual(size, CGSize(width: (200 * scale).rounded(), height: (500 * scale).rounded()))
  }

  /// A Mason root measured by a foreign leaf's host measure during the outer
  /// compute gets its real size in that same pass, not a turn later.
  func test_nestedRootMeasuredByAForeignHostSettlesInTheSamePass() {
    let scale = CGFloat(NSCMason.scale)
    let root = MasonUIView(mason: mason)
    root.display = .Flex
    root.alignItems = .FlexStart
    let leaf = UIView()
    let nested = MasonUIView(mason: mason)
    nested.setSize(120 * NSCMason.scale, 60 * NSCMason.scale)
    leaf.addSubview(nested)
    root.addView(leaf)

    var measures = 0
    mason.setMeasure(for: leaf) { [unowned self] _, _, availableWidth, availableHeight in
      measures += 1
      let width = availableWidth > 0 ? self.spec(availableWidth, 2) : self.spec(0, 0)
      let height = availableHeight > 0 ? self.spec(availableHeight, 2) : self.spec(0, 0)
      return self.unpack(nested.measure(width, height, root: true, viewport: false))
    }

    root.computeWithSize(Float(300 * scale), Float(300 * scale))
    XCTAssertGreaterThan(measures, 1, "the outer pass should rerun once the nested root settles")
    XCTAssertEqual(leaf.frame.size, CGSize(width: 120, height: 60))
    XCTAssertTrue(nested.node.deferredRootSizes.isEmpty)
    XCTAssertTrue(nested.node.settledRootSizes.isEmpty, "settled sizes only last for one outer compute")
  }

  /// Content changes reported during a compute are applied once it returns.
  func test_foreignInvalidationDuringAComputeWaitsForIt() {
    let root = MasonUIView(mason: mason)
    let leaf = UIView()
    root.addView(leaf)
    var width: CGFloat = 40
    var invalidated = false
    mason.setMeasure(for: leaf) { [unowned self] _, _, _, _ in
      if !invalidated {
        invalidated = true
        self.mason.invalidateForeignView(leaf)
      }
      return CGSize(width: width, height: 20)
    }
    root.computeWithSize(-2, -2)
    width = 80
    root.computeWithSize(-2, -2)
    XCTAssertEqual(leaf.frame.width * CGFloat(NSCMason.scale), 80, accuracy: 0.5)
  }

  /// A Mason child added as a plain subview of a foreign container (not
  /// through Mason's node tree) should still resolve to a real, non-zero size.
  func test_masonChildInsideForeignContainerResolvesRealSize() {
    let root = MasonUIView(mason: mason)
    root.frame = CGRect(x: 0, y: 0, width: 300, height: 300)

    let container = UIView(frame: CGRect(x: 0, y: 0, width: 300, height: 80))
    let paragraph = MasonUIView(mason: mason)
    paragraph.setSize(200, 44)
    container.addSubview(paragraph)

    root.addView(container)
    root.computeWithSize(300, 300)

    RunLoop.main.run(until: Date().addingTimeInterval(0.2))
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))

    XCTAssertGreaterThan(paragraph.frame.width, 0, "Mason child inside a foreign container should be visible")
    XCTAssertGreaterThan(paragraph.frame.height, 0, "Mason child inside a foreign container should be visible")
  }

  func test_removingTheLastListenerByIDReleasesItsNode() {
    weak var released: MasonNode?
    autoreleasepool {
      let node = mason.createNode()
      released = node
      let id = mason.addEventListener(node, "alpha") { _ in }
      XCTAssertTrue(mason.removeEventListener(node, "alpha", id: id))
    }
    XCTAssertNil(released, "an empty listener entry must not retain its target")
  }

  func test_removingTheLastListenerTypeReleasesItsNode() {
    weak var released: MasonNode?
    autoreleasepool {
      let node = mason.createNode()
      released = node
      var calls = 0
      mason.addEventListener(node, "alpha") { _ in }
      mason.addEventListener(node, "beta") { _ in calls += 1 }
      XCTAssertTrue(mason.removeEventListener(node, "alpha"))
      mason.dispatch(MasonEvent(type: "beta"), node)
      XCTAssertEqual(calls, 1, "removing one type must keep the others")
      XCTAssertTrue(mason.removeEventListener(node, "beta"))
    }
    XCTAssertNil(released)
  }
}

// Deferred intrinsic queries must not become the host root's final viewport.
extension CoreLayoutInteropTests {
  func test_deferredIntrinsicMeasurePreservesAssignedRootBounds() {
    let scale = NSCMason.scale
    let host = UIView()
    let root = MasonUIView(mason: mason)
    root.display = .Flex
    root.flexDirection = .Column
    root.style.size = MasonSize(.Percent(1), .Percent(1))
    host.addSubview(root)
    let stage = MasonUIView(mason: mason)
    stage.display = .Grid
    stage.flexGrow = 1
    stage.style.gridTemplateColumns = "1fr"
    stage.style.gridTemplateRows = "1fr"
    let confirmation = MasonUIView(mason: mason)
    confirmation.setSize(240 * scale, 200 * scale)
    stage.addView(confirmation)
    root.addView(stage)

    for size in [CGSize(width: 402, height: 874), CGSize(width: 107, height: 300),
                 CGSize(width: 200, height: 500), CGSize(width: 107, height: 300),
                 CGSize(width: 402, height: 874)] {
      host.frame = CGRect(origin: .zero, size: size)
      root.frame = host.bounds
      let pixels = CGSize(width: size.width * CGFloat(scale), height: size.height * CGFloat(scale))
      // Pending intrinsic work must not restore the previous viewport when
      // the host supplies a new box in this pass.
      mason.inCompute = true
      _ = root.measure(spec(0, 0), spec(0, 0), root: true, viewport: false)
      mason.inCompute = false
      _ = root.computeRoot(Float(pixels.width), Float(pixels.height))
      XCTAssertEqual(root.frame.width, size.width, accuracy: 0.5)
      XCTAssertEqual(stage.frame.width, size.width, accuracy: 0.5)
      // Model the foreign host's intrinsic query while the shared engine is locked.
      mason.inCompute = true
      _ = root.measure(spec(0, 0), spec(0, 0), root: true, viewport: false)
      mason.inCompute = false
      _ = root.settleDeferredSizes()

      let intrinsic = root.node.settledRootSizes.first { $0.available == CGSize(width: -2, height: -2) }
      XCTAssertNotNil(intrinsic)
      XCTAssertEqual(intrinsic!.size.width, CGFloat(240 * scale), accuracy: 0.5,
                     "The outer tree must still receive the real intrinsic measurement")
      XCTAssertEqual(root.frame.width, size.width, accuracy: 0.5)
      XCTAssertEqual(root.frame.height, size.height, accuracy: 0.5)
      XCTAssertEqual(stage.frame.width, size.width, accuracy: 0.5)
      XCTAssertEqual(stage.frame.height, size.height, accuracy: 0.5)
      XCTAssertEqual(root.node.computedLayout.width, Float(pixels.width), accuracy: 0.5)
      XCTAssertEqual(root.node.computedLayout.height, Float(pixels.height), accuracy: 0.5)
      XCTAssertEqual(root.computeCache(), pixels)
      XCTAssertEqual(root.node.elementHostRootSize, pixels)
      mason.endPass()
    }
  }
}
