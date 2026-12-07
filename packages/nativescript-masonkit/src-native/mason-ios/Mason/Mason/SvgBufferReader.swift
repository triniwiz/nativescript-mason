import CoreGraphics

/// Reads a mason-core SVG buffer (svg-buffer.schema) into an `SvgDocument`.
struct SvgBufferReader {
  private let base: UnsafeRawPointer
  private var at = SvgBuffer.Header.STRIDE

  init(_ base: UnsafeRawPointer) { self.base = base }

  mutating func document() -> SvgDocument {
    func f32(_ offset: Int) -> CGFloat { CGFloat(base.loadUnaligned(fromByteOffset: offset, as: Float.self)) }
    func i8(_ offset: Int) -> Int { Int(base.loadUnaligned(fromByteOffset: offset, as: Int8.self)) }
    let viewBox = i8(SvgBuffer.Header.HAS_VIEWBOX) != 0
      ? CGRect(x: f32(SvgBuffer.Header.VIEWBOX_X), y: f32(SvgBuffer.Header.VIEWBOX_Y),
               width: f32(SvgBuffer.Header.VIEWBOX_WIDTH), height: f32(SvgBuffer.Header.VIEWBOX_HEIGHT))
      : nil
    let alignX = align(i8(SvgBuffer.Header.ALIGN_X))
    let alignY = align(i8(SvgBuffer.Header.ALIGN_Y))
    let slice = i8(SvgBuffer.Header.SLICE) != 0
    let usesCurrentColor = i8(SvgBuffer.Header.USES_CURRENT_COLOR) != 0
    return SvgDocument(width: f32(SvgBuffer.Header.WIDTH), height: f32(SvgBuffer.Header.HEIGHT), viewBox: viewBox,
                       alignX: alignX, alignY: alignY, slice: slice, ops: ops(), usesCurrentColor: usesCurrentColor)
  }

  private func align(_ v: Int) -> Int? { v == Int(SvgBuffer.Align.NONE) ? nil : v }

  private mutating func u8() -> UInt8 {
    defer { at += 1 }
    return base.loadUnaligned(fromByteOffset: at, as: UInt8.self)
  }

  private mutating func i8() -> Int {
    defer { at += 1 }
    return Int(base.loadUnaligned(fromByteOffset: at, as: Int8.self))
  }

  private mutating func u32() -> UInt32 {
    defer { at += 4 }
    return UInt32(littleEndian: base.loadUnaligned(fromByteOffset: at, as: UInt32.self))
  }

  private mutating func f32() -> CGFloat {
    defer { at += 4 }
    return CGFloat(base.loadUnaligned(fromByteOffset: at, as: Float.self))
  }

  private mutating func flag() -> Bool { u8() != 0 }

  private mutating func ops() -> [SvgOp] {
    let count = Int(u32())
    var out: [SvgOp] = []
    out.reserveCapacity(count)
    for _ in 0..<count {
      switch u8() {
      case SvgBuffer.Op.SHAPE: out.append(.shape(shape()))
      case SvgBuffer.Op.BEGIN_GROUP: out.append(.beginGroup(f32()))
      case SvgBuffer.Op.END_GROUP: out.append(.endGroup)
      case SvgBuffer.Op.BEGIN_CLIP: out.append(.beginClip(clip()))
      case SvgBuffer.Op.END_CLIP: out.append(.endClip)
      case SvgBuffer.Op.IMAGE: out.append(.image(image()))
      case SvgBuffer.Op.MASKED:
        let maskOps = ops()
        let region = clip()
        let luminance = flag()
        out.append(.masked(SvgMask(ops: maskOps, region: region, luminance: luminance), ops()))
      default: preconditionFailure("unknown SVG op")
      }
    }
    return out
  }

  private mutating func shape() -> SvgShape {
    let commands = path()
    let transform = affine()
    let fill = paint()
    let fillOpacity = f32()
    let evenOdd = flag()
    let stroke = paint()
    let strokeOpacity = f32()
    let strokeWidth = f32()
    let cap: SvgLineCap = [.butt, .round, .square][Int(u8())]
    let join: SvgLineJoin = [.miter, .round, .bevel][Int(u8())]
    let miter = f32()
    let dashCount = Int(u32())
    var dashes: [CGFloat]?
    if dashCount > 0 { dashes = (0..<dashCount).map { _ in f32() } }
    return SvgShape(commands: commands, transform: transform, fill: fill, fillOpacity: fillOpacity, evenOdd: evenOdd,
                    stroke: stroke, strokeOpacity: strokeOpacity, strokeWidth: strokeWidth, lineCap: cap, lineJoin: join,
                    miterLimit: miter, dashArray: dashes, dashOffset: f32())
  }

  private mutating func path() -> [SvgPathCommand] {
    var left = Int(u32())
    var out: [SvgPathCommand] = []
    out.reserveCapacity(left / 3)
    while left > 0 {
      left -= 1
      switch Int(f32()) {
      case 0: left -= 2; out.append(.move(f32(), f32()))
      case 1: left -= 2; out.append(.line(f32(), f32()))
      case 2: left -= 6; out.append(.cubic(f32(), f32(), f32(), f32(), f32(), f32()))
      case 3: left -= 4; out.append(.quad(f32(), f32(), f32(), f32()))
      default: out.append(.close)
      }
    }
    return out
  }

  private mutating func affine() -> CGAffineTransform {
    CGAffineTransform(a: f32(), b: f32(), c: f32(), d: f32(), tx: f32(), ty: f32())
  }

  private mutating func clip() -> SvgClip {
    let count = Int(u32())
    var paths: [SvgClipPath] = []
    for _ in 0..<count {
      let commands = path()
      let transform = affine()
      paths.append(SvgClipPath(commands: commands, transform: transform, evenOdd: flag()))
    }
    return SvgClip(paths)
  }

  private mutating func paint() -> SvgPaint {
    switch u8() {
    case SvgBuffer.Paint.CURRENT_COLOR: return .currentColor
    case SvgBuffer.Paint.COLOR: return .color(u32())
    case SvgBuffer.Paint.GRADIENT: return .gradient(gradient())
    case SvgBuffer.Paint.PATTERN:
      let width = f32()
      let height = f32()
      let transform = affine()
      return .pattern(SvgPattern(width: width, height: height, transform: transform, ops: ops()))
    default: return .none
    }
  }

  private mutating func gradient() -> SvgGradient {
    let radial = flag()
    let x1 = f32(), y1 = f32(), x2 = f32(), y2 = f32()
    let cx = f32(), cy = f32(), r = f32(), fx = f32(), fy = f32()
    let spread: SvgSpread = [.pad, .reflect, .repeat][Int(u8())]
    let transform = affine()
    let stops = (0..<Int(u32())).map { _ in SvgGradientStop(offset: f32(), argb: u32(), currentColor: flag()) }
    return SvgGradient(radial: radial, x1: x1, y1: y1, x2: x2, y2: y2, cx: cx, cy: cy, r: r, fx: fx, fy: fy,
                       stops: stops, spread: spread, transform: transform)
  }

  private mutating func image() -> SvgImage {
    let href = string()
    let x = f32(), y = f32()
    let w = f32(), h = f32()
    let alignX = align(i8())
    let alignY = align(i8())
    let slice = flag()
    return SvgImage(href: href, x: x, y: y, width: w.isNaN ? nil : w, height: h.isNaN ? nil : h,
                    alignX: alignX, alignY: alignY, slice: slice, transform: affine(), opacity: f32())
  }

  private mutating func string() -> String {
    let length = Int(u32())
    defer { at += length }
    return String(decoding: UnsafeRawBufferPointer(start: base + at, count: length), as: UTF8.self)
  }
}

/// Reports a run from `svgTextShaper` to mason-core's SVG parser.
private let svgShapeCallback: CSvgShapeFn = { _, text, families, size, weight, italic, letterSpacing, wordSpacing, out in
  guard let text, let families else { return }
  let font = SvgFont(families: String(cString: families).split(separator: "\u{1F}", omittingEmptySubsequences: false).map(String.init),
                     size: CGFloat(size), weight: Int(weight), italic: italic)
  let run = svgTextShaper.shape(String(cString: text), font: font, letterSpacing: CGFloat(letterSpacing), wordSpacing: CGFloat(wordSpacing))
  var floats: [Float] = []
  floats.reserveCapacity(run.commands.count * 7)
  for command in run.commands {
    switch command {
    case let .move(x, y):
      floats.append(0); floats.append(Float(x)); floats.append(Float(y))
    case let .line(x, y):
      floats.append(1); floats.append(Float(x)); floats.append(Float(y))
    case let .cubic(x1, y1, x2, y2, x, y):
      floats.append(2); floats.append(Float(x1)); floats.append(Float(y1)); floats.append(Float(x2))
      floats.append(Float(y2)); floats.append(Float(x)); floats.append(Float(y))
    case let .quad(x1, y1, x, y):
      floats.append(3); floats.append(Float(x1)); floats.append(Float(y1)); floats.append(Float(x)); floats.append(Float(y))
    case .close:
      floats.append(4)
    }
  }
  floats.withUnsafeBufferPointer {
    mason_svg_shape_result(out, Float(run.advance), Float(run.ascent), Float(run.descent), Float(run.xHeight), $0.baseAddress, UInt($0.count))
  }
}

/// Parses `svg` with mason-core; nil when it isn't a usable SVG document.
func parseSvgDocumentInCore(_ svg: String) -> SvgDocument? {
  guard let buffer = mason_svg_parse(svg, svgShapeCallback, nil) else { return nil }
  defer { mason_svg_buffer_release(buffer) }
  guard let data = buffer.pointee.data else { return nil }
  var reader = SvgBufferReader(UnsafeRawPointer(data))
  return reader.document()
}
