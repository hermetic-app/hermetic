# Stage 00 foundation validation

Date: 19 October 2026  
Target: arm64 macOS 26.3.1 (build 25D771280a)

## Toolchain observed

| Tool | Tested version |
| --- | --- |
| rustc | 1.90.0 (1159e78c4 2025-09-14) |
| cargo | 1.90.0 (840b83a10 2025-07-30) |
| Swift | 6.3.3 (swiftlang-6.3.3.1.3 clang-2100.1.1.101) |
| Xcode | 26.6 (build 17F113) |
| macOS SDK | 26.5 |
| bundled swift-format | 6.3.0 |

The repository does not install or change global toolchains. `rust-toolchain.toml`, `.xcode-version`, `Package.swift`, exact Cargo dependency requirements, and `Cargo.lock` record the tested inputs.

## Checks

| Command | Outcome | Evidence |
| --- | --- | --- |
| `make doctor` | Passed | All pinned executable versions matched. |
| `make check-format` | Passed | Rustfmt and strict Swift formatting reported no findings. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed | Both Rust crates compiled without warnings. |
| `cargo test --workspace --locked` | Passed | 8 unit tests passed; fixture correlation, malformed input, unsupported version, empty request ID, null/empty FFI arguments, panic containment, and 128 allocation/read/release cycles were exercised. |
| `make build-macos` | Passed | SwiftPM compiled and linked `hermetic-foundation-harness` against the Rust static archive using the Xcode toolchain. |
| `make smoke-macos` | Passed | Reported `foundation smoke passed: protocol=1 request=foundation-smoke-001`. |

The managed workspace prevented Rustup from refreshing metadata under the user home directory, so validation selected the already-installed `stable-aarch64-apple-darwin` toolchain explicitly. Its version exactly matched the repository's Rust 1.90.0 pin. Repository users running outside that sandbox can use the documented commands directly.

## Boundaries and claims

- The probe is a meaningful cross-language ownership and protocol smoke check; it is not application functionality.
- Markdown parsing, shell execution, PTY ownership, terminal rendering, persistence, secrets, MCP, and native operator UI were not implemented or validated.
- No minimum macOS version, non-arm64 build, signed application, or release readiness is claimed.
- Prototype gates P1–P7 and product acceptance criteria 1–26 remain outstanding.

