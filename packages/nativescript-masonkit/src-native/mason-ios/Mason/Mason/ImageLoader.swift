//
//  ImageLoader.swift
//  Mason
//
//  Fetches, caches and decodes raster sources for `<img>` and CSS images.
//
import Foundation
import ImageIO
#if canImport(UIKit)
import UIKit
#else
import AppKit
#endif

/// Decode the whole source when the box needs at least this share of it.
private let fullSizeShare: CGFloat = 0.8
/// Long side cap (device px) for a box not laid out yet, with no window.
private let unlaidOutCapPx: CGFloat = 4096
private let decodeLaneCount = 4

/// Formats ImageIO can decode on this OS go first.
private let imageAcceptHeader: String = {
  let types = CGImageSourceCopyTypeIdentifiers() as? [String] ?? []
  var accept: [String] = []
  if types.contains("public.avif") { accept.append("image/avif") }
  if types.contains("org.webmproject.webp") { accept.append("image/webp") }
  return (accept + ["image/*", "*/*;q=0.8"]).joined(separator: ",")
}()

/// About 1/16 of RAM for decoded bitmaps, between 32 and 256 MB.
private let decodedCacheBytes: Int = {
  let share = Int(min(ProcessInfo.processInfo.physicalMemory / 16, UInt64(Int.max)))
  return min(max(share, 32 << 20), 256 << 20)
}()

/// `pixelSize` is the full oriented source, used by layout; the bitmap may be smaller.
final class DecodedImage {
  let image: UIImage
  let pixelSize: CGSize
  let decodedLongSide: CGFloat
  let cost: Int

  init(image: UIImage, pixelSize: CGSize, decodedLongSide: CGFloat, cost: Int) {
    self.image = image
    self.pixelSize = pixelSize
    self.decodedLongSide = decodedLongSide
    self.cost = cost
  }

  var isFullSize: Bool { decodedLongSide >= max(pixelSize.width, pixelSize.height) }
}

/// Where a source is shown: size in points (0 until laid out), fit, device scale and cap.
struct ImageBox {
  var size: CGSize
  var fit: ObjectFit
  var scale: CGFloat
  var cap: CGFloat = unlaidOutCapPx

  /// Long side in px that shows `natural` (1 raster px per device px) sharp in this box.
  func longSide(for natural: CGSize) -> CGFloat {
    let long = max(natural.width, natural.height)
    guard natural.width > 0, natural.height > 0, scale > 0 else { return long }
    let iw = natural.width / scale, ih = natural.height / scale
    // A 0 side (auto, not laid out yet) is ignored.
    let kx: CGFloat? = size.width > 0 ? size.width / iw : nil
    let ky: CGFloat? = size.height > 0 ? size.height / ih : nil
    guard kx != nil || ky != nil else { return min(long, cap) }
    let k: CGFloat
    switch fit {
    case .Contain, .ScaleDown: k = min(kx ?? .infinity, ky ?? .infinity)
    case .None: k = 1
    case .Fill, .Cover: k = max(kx ?? 0, ky ?? 0)
    }
    let target = (long * k).rounded(.up)
    return target >= long * fullSizeShare ? long : max(1, target)
  }
}

final class ImageLoader {
  static let shared = ImageLoader(configuration: ImageLoader.defaultConfiguration())

  /// Cancelling the last token for a URL cancels its request.
  final class Token {
    fileprivate let url: URL
    fileprivate let id: Int
    fileprivate init(_ url: URL, _ id: Int) { self.url = url; self.id = id }
  }

  private final class Fetch {
    var task: URLSessionDataTask?
    var waiters: [Int: (Data?, Error?) -> Void] = [:]
  }

  private let session: URLSession
  private let decoded = NSCache<NSString, DecodedImage>()
  private let lanes: [DispatchQueue]
  private let lock = NSLock()
  private var fetches: [URL: Fetch] = [:]
  private var nextId = 0

  init(configuration: URLSessionConfiguration) {
    session = URLSession(configuration: configuration)
    decoded.totalCostLimit = decodedCacheBytes
    lanes = (0..<decodeLaneCount).map { DispatchQueue(label: "org.nativescript.mason.image-decode.\($0)", qos: .userInitiated) }
  }

  /// Own disk cache, separate from the app's `URLCache.shared`.
  static func defaultConfiguration() -> URLSessionConfiguration {
    let config = URLSessionConfiguration.default
    let dir = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first?
      .appendingPathComponent("org.nativescript.mason.images", isDirectory: true)
    config.urlCache = URLCache(memoryCapacity: 16 << 20, diskCapacity: 256 << 20, directory: dir)
    config.httpAdditionalHeaders = ["Accept": imageAcceptHeader]
    return config
  }

  /// `@2x` / `@3x` file names set the scale, as UIKit asset names do.
  static func scale(of url: URL) -> CGFloat {
    let name = url.deletingPathExtension().lastPathComponent
    if name.hasSuffix("@3x") { return 3 }
    if name.hasSuffix("@2x") { return 2 }
    return 1
  }

  /// Memory cache key, separate per `UIImage.scale`.
  static func key(_ src: String, scale: CGFloat) -> String {
    scale == 1 ? src : "\(Int(scale))x|" + src
  }

  // MARK: Fetching

  /// Concurrent fetches of one URL share a request; non-2xx is an error. `done` runs off the main thread.
  @discardableResult
  func fetch(_ url: URL, _ done: @escaping (Data?, Error?) -> Void) -> Token {
    lock.lock()
    nextId += 1
    let token = Token(url, nextId)
    if let pending = fetches[url] {
      pending.waiters[token.id] = done
      lock.unlock()
      return token
    }
    let fetch = Fetch()
    fetch.waiters[token.id] = done
    fetches[url] = fetch
    let task = session.dataTask(with: url) { [weak self] data, response, error in
      self?.complete(url, fetch, data, response, error)
    }
    fetch.task = task
    lock.unlock()
    task.resume()
    return token
  }

  func cancel(_ token: Token) {
    lock.lock()
    var task: URLSessionDataTask?
    if let fetch = fetches[token.url], fetch.waiters.removeValue(forKey: token.id) != nil, fetch.waiters.isEmpty {
      fetches[token.url] = nil
      task = fetch.task
    }
    lock.unlock()
    task?.cancel()
  }

  private func complete(_ url: URL, _ fetch: Fetch, _ data: Data?, _ response: URLResponse?, _ error: Error?) {
    lock.lock()
    if fetches[url] === fetch { fetches[url] = nil }
    let waiters = Array(fetch.waiters.values)
    fetch.waiters.removeAll()
    lock.unlock()
    var failure = error
    if failure == nil, let http = response as? HTTPURLResponse, !(200..<300).contains(http.statusCode) {
      failure = NSError(domain: NSURLErrorDomain, code: NSURLErrorBadServerResponse,
                        userInfo: [NSLocalizedDescriptionKey: "HTTP \(http.statusCode)", NSURLErrorFailingURLErrorKey: url])
    }
    let body = failure == nil ? data : nil
    for done in waiters { done(body, failure) }
  }

  // MARK: Decoding

  func cached(_ key: String) -> DecodedImage? {
    decoded.object(forKey: key as NSString)
  }

  /// A cached decode sharp enough for `box` (nil: full size).
  func cached(_ key: String, for box: ImageBox?) -> DecodedImage? {
    guard let hit = cached(key) else { return nil }
    if hit.isFullSize { return hit }
    guard let box = box else { return nil }
    return hit.decodedLongSide >= box.longSide(for: hit.pixelSize) ? hit : nil
  }

  /// Decodes off the main thread for `box` (nil: full size) and caches under `key`.
  /// One key's decodes run serially, so later ones reuse earlier results.
  func decode(_ data: Data, key: String, box: ImageBox?, scale: CGFloat, _ done: @escaping (DecodedImage?) -> Void) {
    let lane = lanes[Int(UInt(bitPattern: key.hashValue) % UInt(lanes.count))]
    lane.async { [self] in
      if let hit = cached(key, for: box) { done(hit); return }
      let result = ImageLoader.decode(data, box: box, scale: scale)
      if let result = result, (cached(key)?.decodedLongSide ?? 0) < result.decodedLongSide {
        decoded.setObject(result, forKey: key as NSString, cost: result.cost)
      }
      done(result)
    }
  }

  /// The source's pixel size with its EXIF orientation applied.
  static func pixelSize(_ source: CGImageSource) -> CGSize? {
    guard let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
          let w = (props[kCGImagePropertyPixelWidth] as? NSNumber)?.doubleValue,
          let h = (props[kCGImagePropertyPixelHeight] as? NSNumber)?.doubleValue, w > 0, h > 0 else { return nil }
    let orientation = (props[kCGImagePropertyOrientation] as? NSNumber)?.intValue ?? 1
    // Orientations 5-8 swap width and height.
    return orientation >= 5 ? CGSize(width: h, height: w) : CGSize(width: w, height: h)
  }

  /// Decodes upright, no larger than `box` needs; point size is the full source at `scale`.
  static func decode(_ data: Data, box: ImageBox?, scale: CGFloat) -> DecodedImage? {
    guard let source = CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache: false] as CFDictionary),
          let natural = pixelSize(source) else { return nil }
    let long = max(natural.width, natural.height)
    let target = box?.longSide(for: natural) ?? long
    let options: [CFString: Any] = [
      kCGImageSourceCreateThumbnailFromImageAlways: true,
      kCGImageSourceCreateThumbnailWithTransform: true,
      kCGImageSourceShouldCacheImmediately: true,
      kCGImageSourceThumbnailMaxPixelSize: Int(target.rounded(.up)),
    ]
    guard let cg = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
    let decodedLong = CGFloat(max(cg.width, cg.height))
    #if canImport(UIKit)
    let image = UIImage(cgImage: cg, scale: scale * decodedLong / long, orientation: .up)
    #else
    let image = NSImage(cgImage: cg, size: NSSize(width: natural.width / scale, height: natural.height / scale))
    #endif
    return DecodedImage(image: image, pixelSize: natural, decodedLongSide: decodedLong, cost: cg.bytesPerRow * cg.height)
  }
}
