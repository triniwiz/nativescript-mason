#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// A critically damped spring that carries on at the speed the finger left off.
struct SnapSpring {
  private let frequency: CGFloat
  private let speed: CGFloat
  let duration: CFTimeInterval

  /// Moves `distance` points, from `velocity` points per second.
  init(distance: CGFloat, velocity: CGFloat) {
    speed = max(velocity, 0) / distance
    frequency = max(1.5 * speed, min(max(4000 / distance, 3), 12))
    duration = CFTimeInterval((log(distance * 2 + 1) + 2) / frequency)
  }

  /// `t` from 0 to 1 over the duration.
  func progress(_ t: CFTimeInterval) -> CGFloat {
    if t >= 1 { return 1 }
    let s = CGFloat(t * duration)
    return 1 - (1 + (frequency - speed) * s) * exp(-frequency * s)
  }
}

extension MasonNode {
  /// `scroll-margin`, or a scroll container's `scroll-padding`, in points.
  func scrollEdges(margin: Bool) -> (top: CGFloat, right: CGFloat, bottom: CGFloat, left: CGFloat) {
    var edges: [Float] = [0, 0, 0, 0]
    mason_node_scroll_edges(mason.nativePtr, nativePtr, margin, nil, &edges)
    let e = edges.map { CGFloat($0) / CGFloat(NSCMason.scale) }
    return (e[0], e[1], e[2], e[3])
  }
}

// CSS scroll snap; mason-core picks the positions.
extension MasonUIView {
  // A slower release goes to the nearest position, a faster one on in its direction.
  private static let flingVelocity: CGFloat = 50

  private var snaps: Bool {
    node.style.getUInt8(StyleKeys.SCROLL_SNAP_TYPE) != 0 && (_canScrollH || _canScrollV)
  }

  /// Where a scroll to `to` comes to rest; nil when it doesn't snap.
  func snapPosition(from: CGPoint, to: CGPoint, directional: Bool) -> CGPoint? {
    guard snaps else { return nil }
    let scale = CGFloat(NSCMason.scale)
    let range = webScrollRange
    var out: [Float] = [0, 0]
    guard mason_node_snap_scroll(node.mason.nativePtr, node.nativePtr, Float(from.x * scale), Float(from.y * scale),
                                 Float(to.x * scale), Float(to.y * scale), Float(range.x * scale), Float(range.y * scale),
                                 directional, nil, &out) else { return nil }
    return _pixelAligned(CGPoint(x: CGFloat(out[0]) / scale, y: CGFloat(out[1]) / scale))
  }

  /// Takes a drag let go at `velocity` to a snap position; false leaves it to the usual momentum.
  func snapRelease(_ velocity: CGPoint) -> Bool {
    guard snaps else { return false }
    let from = _clampScrollOffset(contentOffset)
    let fling = hypot(velocity.x, velocity.y) > MasonUIView.flingVelocity
    let reach = fling ? -1 / (1000 * log(MasonUIView.decelerationPerMs)) : 0
    let end = CGPoint(x: from.x + velocity.x * reach, y: from.y + velocity.y * reach)
    guard let rest = snapPosition(from: from, to: end, directional: fling) else { return false }
    if rest == _clampScrollOffset(end) { return false }
    let d = CGPoint(x: rest.x - contentOffset.x, y: rest.y - contentOffset.y)
    let horizontal = abs(d.x) > abs(d.y)
    let distance = horizontal ? d.x : d.y
    guard distance != 0 else {
      _isScrolling = false
      _scrollMotionEnded()
      return true
    }
    let v = (horizontal ? velocity.x : velocity.y) * (distance < 0 ? -1 : 1)
    _animateScroll(to: rest, spring: SnapSpring(distance: abs(distance), velocity: v))
    return true
  }

  /// Keeps what this was snapped to snapped after a layout.
  func snapAfterLayout() {
    guard snaps, !_scrollInMotion else { return }
    let scale = CGFloat(NSCMason.scale)
    let range = webScrollRange
    let at = contentOffset
    var out: [Float] = [0, 0]
    guard mason_node_resnap_scroll(node.mason.nativePtr, node.nativePtr, Float(at.x * scale), Float(at.y * scale),
                                   Float(range.x * scale), Float(range.y * scale), nil, &out) else { return }
    let to = _pixelAligned(CGPoint(x: CGFloat(out[0]) / scale, y: CGFloat(out[1]) / scale))
    if to != at { _setScrollOrigin(to) }
  }
}
