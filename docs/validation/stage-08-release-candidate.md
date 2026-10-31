# Stage 08 macOS release-candidate report

Date: 31 October 2026

## Candidate

- Product: Hermetic Operator 0.1.0 build 1
- Bundle ID: `app.hermetic.operator`
- Artifact: `.build/release/Hermetic-Operator-0.1.0-arm64.zip`
- App: `.build/release/Hermetic Operator.app`
- Architecture: arm64 only
- Declared and inspected minimum: macOS 13.0
- Build host: arm64 macOS 26.3.1 (25D771280a), Rust 1.90.0, Swift 6.3.3, Xcode 26.6
- Signing: unsigned
- Notarization: not submitted
- Publication: not performed or authorized

The archive checksum is emitted beside the archive by `make package-release-macos`; regenerate and use that sidecar for the current local artifact rather than copying a historical hash from this report.

## Reproducible local procedure

After preparing the exact SwiftTerm checkout with `make setup-terminal-prototype`:

```sh
make package-release-macos
```

This performs release Rust/Swift builds, records build metadata and component inventory, verifies every packaged executable, smoke-tests the bundled operator bridge against isolated storage, creates the zip with `ditto`, and writes SHA-256 and plaintext manifest sidecars. SwiftTerm is fixed at commit `2dad6a1e516f755bed77cf9bbd09455062f54758`; the build rejects a missing pin or patch.

The candidate records the committed base revision and whether the source tree was dirty. The Stage 08 candidate necessarily records `source_state=dirty` because it contains the uncommitted Stage 08 implementation. A release from a clean committed checkout remains required before publication.

## Package inspection and runtime validation

`make verify-release-macos` passed. The main executable, `operator-bridge`, and `hermetic-mcp` are executable arm64 Mach-O files with load-command minimum macOS 13.0 and only `/usr/lib` or `/System/Library` dynamic dependencies. The app contains its plist, MIT license, notices, Cargo component inventory, exact renderer pin, and build metadata. The bundle's helper paths match the native resolver and generated MCP configuration design.

An archive was extracted into a fresh temporary directory and verified again. The extracted app was then launched directly, without `swift run`, Cargo, or helper overrides, against isolated fake-secret storage. It loaded the demo through its bundled bridge, marked an immutable version reviewed, approved the whole three-step runbook, executed three real Bash attempts with capture healthy, retained an exported value and `/tmp` cwd across steps, and visibly reached `finished/awaiting_approval`. The aggregate automated release flow additionally covers manual input/resume, failure/retry, bundle release, and confirmed output cleanup.

The real login-Keychain adapter's synthetic create/read/delete test passed in release mode. Prior native pairing validation observed mode 0700 credential directories and mode 0600 credential files/sockets; the package contains the same verified release helpers. The application socket is app-lifetime only and protects against other OS users, not compromise of the logged-in account.

## Signing and target matrix

| Target/gate | Result |
| --- | --- |
| arm64 macOS 26.3.1 build host | App and archive built, verified, extracted, and executed. |
| Real macOS login Keychain on build host | Synthetic round trip passed and removed its item. |
| Developer ID signature | Blocked: no authorized `HERMETIC_SIGN_IDENTITY` supplied. The script refused with exit 2. |
| Apple notarization/stapling | Blocked: no authorized `HERMETIC_NOTARY_PROFILE` supplied. The script refused with exit 2. |
| Clean second Mac or VM | Not run: no clean target was available. Fresh extraction on the build host is not represented as a clean-machine test. |
| x86_64 macOS | Not run: no target machine/toolchain validation was available. |
| macOS 13/14/15 runtime | Not run: binary minimum load commands were inspected, but those systems were unavailable. |
| Linux/Windows | Not implemented or tested; see `docs/portability.md`. |

P7 is therefore **partial**. This is a reproducible local unsigned release candidate for the tested arm64 host, not a signed/notarized/publicly installable release.

## Remaining release risks

- Run a clean committed checkout build, compare component/license inventories, and obtain legal review of third-party notices.
- Sign inner helpers then the app with an authorized Developer ID, notarize/staple, run `scripts/package-release-macos.sh` directly to preserve the signed app, and repeat verification without weakening Gatekeeper.
- Exercise install, pairing, Keychain prompts, execution, disclosure, cleanup, relaunch, and removal on clean supported macOS versions and both claimed architectures.
- Decide supported OS/architecture policy from those results; do not infer compatibility solely from the deployment target.
- Publication/upload requires a separate authorization and release-channel decision.
