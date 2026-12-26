import XCTest
@testable import Mason

private final class SnapPan: UIPanGestureRecognizer {
  var simulatedState: UIGestureRecognizer.State = .began
  var delta: CGPoint = .zero
  var speed: CGPoint = .zero
  override var state: UIGestureRecognizer.State {
    get { simulatedState }
    set { simulatedState = newValue }
  }
  override func translation(in view: UIView?) -> CGPoint { delta }
  override func velocity(in view: UIView?) -> CGPoint { speed }
}

final class ScrollSnapTests: XCTestCase {
  private var window: UIWindow!

  // Four 300pt pages in a 300x100 row.
  private func pager(_ page: String = "scroll-snap-align: start") -> MasonUIView {
    let view = MasonUIView(mason: NSCMason.shared)
    apply(view, "display: flex; width: 300px; height: 100px; overflow: auto; scroll-snap-type: x mandatory")
    for _ in 0..<4 {
      let child = MasonUIView(mason: NSCMason.shared)
      apply(child, "flex: 0 0 300px; height: 80px; \(page)")
      view.addView(child)
    }
    window = UIWindow(frame: CGRect(x: 0, y: 0, width: 400, height: 400))
    window.addSubview(view)
    layout(view)
    return view
  }

  private func apply(_ view: MasonUIView, _ css: String) {
    XCTAssertEqual(view.style.applyDeclarations(css).count, 0, css)
  }

  private func layout(_ view: MasonUIView) {
    view.frame = CGRect(x: 0, y: 0, width: 300, height: 100)
    view.computeWithSize(300 * NSCMason.scale, 100 * NSCMason.scale)
    view.setNeedsLayout()
    view.layoutIfNeeded()
  }

  private func spin(_ seconds: TimeInterval) {
    RunLoop.main.run(until: Date().addingTimeInterval(seconds))
  }

  private func release(_ view: MasonUIView, _ dx: CGFloat, speed: CGFloat) {
    let pan = SnapPan()
    view._handleScrollPan(pan)
    pan.simulatedState = .changed
    pan.delta = CGPoint(x: -dx, y: 0)
    view._handleScrollPan(pan)
    pan.simulatedState = .ended
    pan.speed = CGPoint(x: -speed, y: 0)
    view._handleScrollPan(pan)
    let deadline = Date().addingTimeInterval(3)
    while view._scrollInMotion && Date() < deadline { spin(0.02) }
    spin(0.05)
  }

  func testADragRestsOnTheNearestPageAndAFlickOnTheNext() {
    let view = pager()
    var ends = 0
    _ = view.addEventListener("scrollend") { _ in ends += 1 }
    release(view, 100, speed: 0)
    XCTAssertEqual(view.contentOffset.x, 0)
    release(view, 160, speed: 0)
    XCTAssertEqual(view.contentOffset.x, 300)
    release(view, 40, speed: 300)
    XCTAssertEqual(view.contentOffset.x, 600)
    release(view, -40, speed: -300)
    XCTAssertEqual(view.contentOffset.x, 300)
    XCTAssertEqual(ends, 4)
  }

  func testAStopCatchesAFling() {
    let view = pager("scroll-snap-align: start; scroll-snap-stop: always")
    release(view, 40, speed: 3000)
    XCTAssertEqual(view.contentOffset.x, 300)
  }

  func testSeeksSnapAndRelativeOnesInTheirDirection() {
    let view = pager()
    view.mason_scrollTo(100, 0, false)
    XCTAssertEqual(view.contentOffset.x, 0)
    view.mason_scrollRelative(10, .nan, false)
    XCTAssertEqual(view.contentOffset.x, 300)
    view.mason_scrollRelative(290, .nan, false)
    XCTAssertEqual(view.contentOffset.x, 0)
  }

  func testALayoutKeepsTheSnappedPage() {
    let view = pager()
    view.webScrollTo(600, 0, smooth: false)
    apply(view.subviews[0] as! MasonUIView, "flex-basis: 350px")
    layout(view)
    XCTAssertEqual(view.contentOffset.x, 650)
    apply(view, "scroll-snap-type: none")
    layout(view)
    view.webScrollTo(610, 0, smooth: false)
    XCTAssertEqual(view.contentOffset.x, 610)
  }

  func testScrollIntoViewKeepsThePaddingAndMargin() {
    let view = pager()
    apply(view, "scroll-snap-type: none; scroll-padding-left: 10%")
    let page = view.subviews[1] as! MasonUIView
    apply(page, "scroll-margin-left: 5px")
    layout(view)
    MasonWebScroll.scrollIntoView(page, block: 0, inline: 0, smooth: false)
    XCTAssertEqual(view.contentOffset.x, 300 - 30 - 5)
  }

  func testTheSpringStartsAtTheReleaseSpeedAndDoesNotOvershoot() {
    for (distance, velocity) in [(300, 0), (300, 600), (40, 3000), (2500, 5000)] as [(CGFloat, CGFloat)] {
      let spring = SnapSpring(distance: distance, velocity: velocity)
      let start = spring.progress(0.001) * distance / CGFloat(spring.duration * 0.001)
      XCTAssertEqual(start, velocity, accuracy: max(20, velocity * 0.05))
      var last: CGFloat = 0
      for i in 0...100 {
        let p = spring.progress(Double(i) / 100)
        XCTAssertGreaterThanOrEqual(p, last)
        XCTAssertLessThanOrEqual(p, 1)
        last = p
      }
      XCTAssertGreaterThan(spring.progress(0.999) * distance, distance - 1)
    }
  }
}
