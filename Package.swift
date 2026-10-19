// swift-tools-version: 6.3

import PackageDescription

let package = Package(
  name: "HermeticFoundation",
  products: [
    .executable(name: "hermetic-foundation-harness", targets: ["HermeticFoundationHarness"])
  ],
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
  ]
)
