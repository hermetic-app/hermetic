// swift-tools-version: 6.2

import Foundation
import PackageDescription

let swiftTermPath =
  ProcessInfo.processInfo.environment["HERMETIC_SWIFTTERM_PATH"] ?? ".build/vendor/SwiftTerm"

let package = Package(
  name: "HermeticTerminalPrototype",
  platforms: [.macOS(.v13)],
  dependencies: [.package(name: "SwiftTerm", path: swiftTermPath)],
  targets: [
    .executableTarget(
      name: "HermeticTerminalPrototype",
      dependencies: [.product(name: "SwiftTerm", package: "SwiftTerm")]
    )
  ]
)
