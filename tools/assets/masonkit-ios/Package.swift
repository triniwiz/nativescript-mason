// swift-tools-version:5.5
import PackageDescription

let package = Package(
  name: "Mason",
  products: [.library(name: "Mason", targets: ["Mason"])],
  targets: [.binaryTarget(name: "Mason", path: "Mason.xcframework.zip")]
)
