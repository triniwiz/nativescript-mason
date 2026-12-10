//
//  ImageLoaderTests.swift
//  MasonTests
//
//  Image loading: shared requests, cancellation, HTTP errors, decode size, EXIF, `src` races.
//

import XCTest
import UIKit
import ImageIO
@testable import Mason

/// Answers every request with `handler`'s status and body after `delay`; counts starts and stops.
private final class StubImageProtocol: URLProtocol {
  private static let lock = NSLock()
  static var handler: (URLRequest) -> (Int, Data) = { _ in (200, Data()) }
  static var delay: TimeInterval = 0.1
  private static var _started = 0, _stopped = 0
  static var started: Int { lock.lock(); defer { lock.unlock() }; return _started }
  static var stopped: Int { lock.lock(); defer { lock.unlock() }; return _stopped }
  static func reset() { lock.lock(); _started = 0; _stopped = 0; lock.unlock() }

  private var cancelled = false

  override class func canInit(with request: URLRequest) -> Bool { true }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

  override func startLoading() {
    StubImageProtocol.lock.lock(); StubImageProtocol._started += 1; StubImageProtocol.lock.unlock()
    DispatchQueue.global().asyncAfter(deadline: .now() + StubImageProtocol.delay) { [self] in
      guard !cancelled, let url = request.url else { return }
      let (status, body) = StubImageProtocol.handler(request)
      let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: nil)!
      client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
      client?.urlProtocol(self, didLoad: body)
      client?.urlProtocolDidFinishLoading(self)
    }
  }

  override func stopLoading() {
    cancelled = true
    StubImageProtocol.lock.lock(); StubImageProtocol._stopped += 1; StubImageProtocol.lock.unlock()
  }
}

final class ImageLoaderTests: XCTestCase {

  private var loader: ImageLoader!

  override func setUp() {
    super.setUp()
    StubImageProtocol.reset()
    StubImageProtocol.delay = 0.1
    let config = URLSessionConfiguration.ephemeral
    config.protocolClasses = [StubImageProtocol.self]
    config.urlCache = nil
    loader = ImageLoader(configuration: config)
  }

  private func encode(_ width: Int, _ height: Int, type: String = "public.png", orientation: Int? = nil) -> Data {
    let ctx = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.setFillColor(red: 1, green: 0, blue: 0, alpha: 1)
    ctx.fill(CGRect(x: 0, y: 0, width: width, height: height))
    let out = NSMutableData()
    let dest = CGImageDestinationCreateWithData(out, type as CFString, 1, nil)!
    let props = orientation.map { [kCGImagePropertyOrientation: $0] as CFDictionary }
    CGImageDestinationAddImage(dest, ctx.makeImage()!, props)
    XCTAssertTrue(CGImageDestinationFinalize(dest))
    return out as Data
  }

  private func writeTemp(_ data: Data, name: String = "img.png") -> String {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
    try! FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    let url = dir.appendingPathComponent(name)
    try! data.write(to: url)
    return url.path
  }

  // MARK: - Decode size

  func testBoxPicksTheLongSideTheFitNeeds() {
    let natural = CGSize(width: 1200, height: 600)
    // 1 raster px is 1 device px, so at scale 3 the source is 400x200 pt.
    var box = ImageBox(size: CGSize(width: 100, height: 100), fit: .Cover, scale: 3)
    XCTAssertEqual(box.longSide(for: natural), 600, "cover fills the 100 pt height: half the source")
    box.fit = .Contain
    XCTAssertEqual(box.longSide(for: natural), 300)
    box.fit = .Fill
    XCTAssertEqual(box.longSide(for: natural), 600, "fill can't undersample either axis")
    box.fit = .None
    XCTAssertEqual(box.longSide(for: natural), 1200)
    box.fit = .ScaleDown
    XCTAssertEqual(box.longSide(for: natural), 300)

    box = ImageBox(size: CGSize(width: 100, height: 0), fit: .Fill, scale: 3)
    XCTAssertEqual(box.longSide(for: natural), 300, "an auto height still at 0 doesn't count")
    box = ImageBox(size: .zero, fit: .Fill, scale: 3, cap: 900)
    XCTAssertEqual(box.longSide(for: natural), 900, "not laid out: capped")
    box = ImageBox(size: CGSize(width: 350, height: 175), fit: .Fill, scale: 3)
    XCTAssertEqual(box.longSide(for: natural), 1200, "close to full size decodes it all")
  }

  func testDecodeDownsamplesButKeepsTheSourceSize() {
    let box = ImageBox(size: CGSize(width: 50, height: 25), fit: .Fill, scale: 2)
    let result = ImageLoader.decode(encode(400, 200), box: box, scale: 1)!
    XCTAssertEqual(result.pixelSize, CGSize(width: 400, height: 200))
    XCTAssertEqual(result.image.cgImage?.width, 100)
    XCTAssertEqual(result.image.cgImage?.height, 50)
    XCTAssertFalse(result.isFullSize)
    XCTAssertEqual(result.image.size, CGSize(width: 400, height: 200), "point size is the whole source")

    let full = ImageLoader.decode(encode(400, 200), box: nil, scale: 2)!
    XCTAssertTrue(full.isFullSize)
    XCTAssertEqual(full.image.cgImage?.width, 400)
    XCTAssertEqual(full.image.size, CGSize(width: 200, height: 100), "@2x")
  }

  func testExifOrientationIsApplied() {
    // Orientation 6: stored landscape, displayed portrait.
    let result = ImageLoader.decode(encode(40, 20, type: "public.jpeg", orientation: 6), box: nil, scale: 1)!
    XCTAssertEqual(result.pixelSize, CGSize(width: 20, height: 40))
    XCTAssertEqual(result.image.cgImage?.width, 20)
    XCTAssertEqual(result.image.cgImage?.height, 40)
    XCTAssertEqual(result.image.imageOrientation, .up)
  }

  func testUndecodableDataGivesNothing() {
    XCTAssertNil(ImageLoader.decode(Data("<html>not found</html>".utf8), box: nil, scale: 1))
  }

  func testScaleFromName() {
    XCTAssertEqual(ImageLoader.scale(of: URL(fileURLWithPath: "/a/icon@2x.png")), 2)
    XCTAssertEqual(ImageLoader.scale(of: URL(string: "https://x.test/icon@3x.png?v=1")!), 3)
    XCTAssertEqual(ImageLoader.scale(of: URL(string: "https://x.test/icon.png")!), 1)
    XCTAssertNotEqual(ImageLoader.key("a@2x.png", scale: 2), ImageLoader.key("a@2x.png", scale: 1))
  }

  func testCacheKeepsTheSharperDecode() {
    let data = encode(400, 400)
    let small = ImageBox(size: CGSize(width: 20, height: 20), fit: .Fill, scale: 2)
    let big = ImageBox(size: CGSize(width: 100, height: 100), fit: .Fill, scale: 2)
    let done = expectation(description: "decoded")
    loader.decode(data, key: "k", box: small, scale: 1) { _ in
      self.loader.decode(data, key: "k", box: big, scale: 1) { _ in
        self.loader.decode(data, key: "k", box: small, scale: 1) { _ in done.fulfill() }
      }
    }
    wait(for: [done], timeout: 5)
    XCTAssertEqual(loader.cached("k")?.decodedLongSide, 200)
    XCTAssertNotNil(loader.cached("k", for: small))
    XCTAssertNil(loader.cached("k", for: nil), "not the whole source")
  }

  func testDefaultSessionHasItsOwnCacheAndAcceptsImages() {
    let config = ImageLoader.defaultConfiguration()
    XCTAssertNotNil(config.urlCache)
    XCTAssertFalse(config.urlCache === URLCache.shared)
    XCTAssertGreaterThanOrEqual(config.urlCache!.diskCapacity, 100 << 20)
    let accept = config.httpAdditionalHeaders?["Accept"] as? String ?? ""
    XCTAssertTrue(accept.contains("image/webp"), accept)
    XCTAssertTrue(accept.hasSuffix("*/*;q=0.8"), accept)
  }

  // MARK: - Fetching

  func testHttpErrorReportsTheStatus() {
    StubImageProtocol.handler = { _ in (404, Data("missing".utf8)) }
    let done = expectation(description: "fetched")
    loader.fetch(URL(string: "https://img.test/missing.png")!) { data, error in
      XCTAssertNil(data)
      XCTAssertEqual(error?.localizedDescription, "HTTP 404")
      done.fulfill()
    }
    wait(for: [done], timeout: 5)
  }

  func testSameUrlAtOnceSharesOneRequest() {
    let png = encode(8, 8)
    StubImageProtocol.handler = { _ in (200, png) }
    let url = URL(string: "https://img.test/shared.png")!
    let done = expectation(description: "both")
    done.expectedFulfillmentCount = 2
    for _ in 0..<2 {
      loader.fetch(url) { data, error in
        XCTAssertNil(error)
        XCTAssertEqual(data, png)
        done.fulfill()
      }
    }
    wait(for: [done], timeout: 5)
    XCTAssertEqual(StubImageProtocol.started, 1)
  }

  func testCancellingOneCallerKeepsTheOthers() {
    let png = encode(8, 8)
    StubImageProtocol.handler = { _ in (200, png) }
    let url = URL(string: "https://img.test/kept.png")!
    let cancelled = expectation(description: "cancelled caller")
    cancelled.isInverted = true
    let kept = expectation(description: "kept caller")
    let token = loader.fetch(url) { _, _ in cancelled.fulfill() }
    loader.fetch(url) { data, _ in
      XCTAssertEqual(data, png)
      kept.fulfill()
    }
    loader.cancel(token)
    wait(for: [kept, cancelled], timeout: 1)
    XCTAssertEqual(StubImageProtocol.stopped, 1, "the request finished, it wasn't cancelled")
  }

  func testCancellingTheLastCallerCancelsTheRequest() {
    StubImageProtocol.delay = 0.5
    let url = URL(string: "https://img.test/gone.png")!
    let never = expectation(description: "no callback")
    never.isInverted = true
    let token = loader.fetch(url) { _, _ in never.fulfill() }
    let started = expectation(description: "started")
    DispatchQueue.global().async {
      while StubImageProtocol.started == 0 { usleep(1000) }
      started.fulfill()
    }
    wait(for: [started], timeout: 2)
    loader.cancel(token)
    wait(for: [never], timeout: 0.8)
    XCTAssertEqual(StubImageProtocol.stopped, 1)

    // The URL can be fetched again afterwards.
    StubImageProtocol.delay = 0.01
    let again = expectation(description: "again")
    loader.fetch(url) { _, _ in again.fulfill() }
    wait(for: [again], timeout: 2)
  }

  // MARK: - <img>

  func testImgDecodesForItsBoxAndLaysOutAtTheSourceSize() {
    let img = NSCMason.shared.createImageView()
    img.frame = CGRect(x: 0, y: 0, width: 30, height: 30)
    let loaded = expectation(description: "loaded")
    img.onStateChange = { state, _ in if state == .Loaded { loaded.fulfill() } }
    img.src = writeTemp(encode(1200, 600))
    wait(for: [loaded], timeout: 5)
    XCTAssertEqual(img.naturalPixelSize, CGSize(width: 1200, height: 600))
    let decodedWidth = img.image?.cgImage?.width ?? 0
    XCTAssertGreaterThan(decodedWidth, 0)
    XCTAssertLessThan(decodedWidth, 1200, "a 30 pt box doesn't need 1200 px")
  }

  func testImgDecodesSharperWhenItsBoxGrows() {
    let img = NSCMason.shared.createImageView()
    img.frame = CGRect(x: 0, y: 0, width: 20, height: 20)
    let loaded = expectation(description: "loaded")
    img.onStateChange = { state, _ in if state == .Loaded { loaded.fulfill() } }
    img.src = writeTemp(encode(1200, 1200))
    wait(for: [loaded], timeout: 5)
    let small = img.image?.cgImage?.width ?? 0
    XCTAssertLessThan(small, 1200)

    var events = 0
    img.onStateChange = { _, _ in events += 1 }
    img.frame = CGRect(x: 0, y: 0, width: 400, height: 400)
    img.layoutSubviews()
    let sharper = expectation(description: "sharper")
    DispatchQueue.global().async {
      for _ in 0..<500 {
        var width = 0
        DispatchQueue.main.sync { width = img.image?.cgImage?.width ?? 0 }
        if width > small { sharper.fulfill(); return }
        usleep(10_000)
      }
    }
    wait(for: [sharper], timeout: 6)
    XCTAssertEqual(img.naturalPixelSize, CGSize(width: 1200, height: 1200))
    XCTAssertEqual(events, 0, "a sharper bitmap isn't a new load")
  }

  func testNewerSrcWins() {
    let img = NSCMason.shared.createImageView()
    img.frame = CGRect(x: 0, y: 0, width: 50, height: 50)
    var loads: [CGSize] = []
    let loaded = expectation(description: "loaded")
    img.onStateChange = { state, _ in
      if state == .Loaded { loads.append(img.naturalPixelSize); loaded.fulfill() }
    }
    img.src = writeTemp(encode(900, 300))
    img.src = writeTemp(encode(60, 40))
    wait(for: [loaded], timeout: 5)
    // Give a stale load time to land.
    let settle = expectation(description: "settle")
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { settle.fulfill() }
    wait(for: [settle], timeout: 2)
    XCTAssertEqual(loads, [CGSize(width: 60, height: 40)])
    XCTAssertEqual(img.naturalPixelSize, CGSize(width: 60, height: 40))
  }

  func testCoverIsClippedWhenTheImageArrivesInAnAlreadyLaidOutBox() {
    let img = NSCMason.shared.createImageView()
    img.style.objectFit = .Cover
    img.frame = CGRect(x: 0, y: 0, width: 40, height: 40)
    img.layer.layoutIfNeeded()
    let loaded = expectation(description: "loaded")
    img.onStateChange = { state, _ in if state == .Loaded { loaded.fulfill() } }
    img.src = writeTemp(encode(300, 200))
    wait(for: [loaded], timeout: 5)
    img.layer.layoutIfNeeded()
    let content = img.masonLayer.contentsLayer
    XCTAssertEqual(content.frame, img.bounds)
    XCTAssertEqual(content.contentsGravity, .resize)
    XCTAssertEqual(content.contentsRect.width, 2.0 / 3.0, accuracy: 0.001, "the middle two thirds of a 3:2 image")
  }

  func testImgUndecodableFileIsAnError() {
    let img = NSCMason.shared.createImageView()
    let failed = expectation(description: "error")
    img.onStateChange = { state, _ in if state == .Error { failed.fulfill() } }
    img.src = writeTemp(Data("nope".utf8), name: "broken.png")
    wait(for: [failed], timeout: 5)
    XCTAssertNil(img.image)
  }
}
