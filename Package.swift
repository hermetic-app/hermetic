// swift-tools-version: 6.2

import Foundation
import PackageDescription

let swiftTermPath =
  ProcessInfo.processInfo.environment["HERMETIC_SWIFTTERM_PATH"]
  ?? "prototypes/macos-terminal/.build/vendor/SwiftTerm"

let package = Package(
  name: "HermeticFoundation",
  platforms: [.macOS(.v13)],
  products: [
    .executable(name: "hermetic-foundation-harness", targets: ["HermeticFoundationHarness"]),
    .executable(name: "hermetic-operator", targets: ["HermeticOperatorApp"]),
    .library(name: "HermeticOperatorKit", targets: ["HermeticOperatorKit"]),
  ],
  dependencies: [.package(name: "SwiftTerm", path: swiftTermPath)],
  targets: [
    .systemLibrary(
      name: "CHermetic",
      path: "apps/macos/CHermetic"
    ),
    .executableTarget(
      name: "HermeticFoundationHarness",
      dependencies: ["CHermetic"],
      path: "apps/macos/HermeticFoundationHarness"
    ),
    .target(
      name: "HermeticOperatorKit",
      path: "apps/macos/HermeticOperatorKit"
    ),
    .executableTarget(
      name: "HermeticOperatorApp",
      dependencies: [
        "HermeticOperatorKit",
        .product(name: "SwiftTerm", package: "SwiftTerm"),
      ],
      path: "apps/macos/HermeticOperatorApp"
    ),
    .testTarget(
      name: "HermeticOperatorKitTests",
      dependencies: ["HermeticOperatorKit"],
      path: "apps/macos/HermeticOperatorKitTests"
    ),
  ]
)
