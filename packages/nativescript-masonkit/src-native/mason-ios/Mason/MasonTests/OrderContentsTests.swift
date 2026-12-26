import XCTest
@testable import Mason

/// CSS `order` and `display: contents` on native views.
final class OrderContentsTests: XCTestCase {
  private let mason = NSCMason.shared
  private var kept: [UIView] = []

  private func box(_ width: Float, _ height: Float = 10) -> MasonUIView {
    let view = mason.createView()
    view.style.size = MasonSize(.Points(width * NSCMason.scale), .Points(height * NSCMason.scale))
    kept.append(view)
    return view
  }

  private func flexRoot() -> MasonUIView {
    let root = box(200, 50)
    root.style.display = .Flex
    return root
  }

  private func render(_ view: UIView) -> (Int, Int) -> UIColor {
    let format = UIGraphicsImageRendererFormat()
    format.scale = 1
    let image = UIGraphicsImageRenderer(bounds: view.bounds, format: format).image { view.layer.render(in: $0.cgContext) }
    let data = image.cgImage!.dataProvider!.data!, row = image.cgImage!.bytesPerRow
    let bytes = CFDataGetBytePtr(data)!
    return { x, y in
      let p = y * row + x * 4
      return UIColor(red: CGFloat(bytes[p + 2]) / 255, green: CGFloat(bytes[p + 1]) / 255, blue: CGFloat(bytes[p]) / 255, alpha: CGFloat(bytes[p + 3]) / 255)
    }
  }

  func testOrderMovesItemsWithoutMovingViews() {
    let root = flexRoot()
    let items = [box(10), box(20), box(30)]
    items.forEach { root.addView($0) }
    items[2].style.order = -1
    root.computeWithSize(200, 50)
    XCTAssertEqual(items.map { $0.frame.minX }, [30, 40, 0])
    XCTAssertEqual(root.subviews, items)
  }

  func testContentsLaysOutItsChildrenInItsParentAndDrawsNothing() {
    let root = flexRoot()
    let wrapper = box(100, 100), first = box(10), child = box(20), last = box(30)
    wrapper.style.display = .Contents
    wrapper.style.backgroundColor = 0xFFFF0000
    wrapper.style.padding = MasonRect(.Points(9), .Points(9), .Points(9), .Points(9))
    wrapper.style.overflow = MasonPoint(.Hidden, .Hidden)
    wrapper.addView(child)
    [first, wrapper, last].forEach { root.addView($0) }
    root.computeWithSize(200, 50)

    XCTAssertEqual(wrapper.style.display, .Contents)
    XCTAssertEqual(child.convert(CGPoint.zero, to: root), CGPoint(x: 10, y: 0))
    XCTAssertEqual(last.frame.minX, 30)
    XCTAssertFalse(wrapper.clipsToBounds)
    var alpha: CGFloat = 1
    render(wrapper)(5, 20).getWhite(nil, alpha: &alpha)
    XCTAssertEqual(alpha, 0)
    XCTAssertTrue(root.hitTest(CGPoint(x: 15, y: 5), with: nil) === child)
    XCTAssertTrue(root.hitTest(CGPoint(x: 150, y: 40), with: nil) === root)

    wrapper.style.display = .Block
    root.computeWithSize(200, 50)
    XCTAssertEqual(last.frame.minX, 110)
    render(wrapper)(50, 40).getWhite(nil, alpha: &alpha)
    XCTAssertEqual(alpha, 1)
  }
}
