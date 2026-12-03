# Tauri unsigned macOS ZIP candidate

Date: 27 November 2026. Build host: arm64 macOS 26.3.1. This is a local installation test artifact, not a beta release or signed distribution.

| Check | Result |
| --- | --- |
| `./scripts/package-tauri-macos-zip.sh` | Passed. Rebuilt the React frontend, `operator-bridge`, `hermetic-mcp`, and Tauri app with `MACOSX_DEPLOYMENT_TARGET=13.0`, then created the ZIP with `ditto --keepParent`. |
| `./scripts/verify-tauri-macos-zip.sh` on the generated ZIP | Passed. SHA-256 and ZIP integrity checked; extracted bundle ID was `com.hermetic.operator.prototype`, version `0.1.0`, and declared minimum macOS `13.0`. |
| Extracted executables | `hermetic-tauri-prototype`, `operator-bridge`, and `hermetic-mcp` were executable arm64 Mach-O files with `minos 13.0` and no non-system dynamic library paths. |
| Extracted helper smoke | `bootstrap_demo` and `projects` succeeded using fake secrets and a disposable database/capture root. No real Keychain item was created by the verifier. |
| Signing | No Developer ID team identifier; marked unsigned for distribution. Notarization was not submitted. |

Artifact: `.build/tauri-release/Hermetic-Tauri-0.1.0-macos-arm64-unsigned-20261127T055659Z.zip` (7.2 MiB). SHA-256: `e41731fe84fc39dd9e97910703f16b34a459f2f46033f3ea704692dc3574d8ad`. The adjacent `.sha256` and `.manifest.txt` files belong with the ZIP. The manifest records Git HEAD `86f822832f982be0d1fc5eaac55fdfb720cfc91c` and `source_state=modified` because this candidate includes uncommitted implementation work.

The operator installed this ZIP on the same development account. First launch found that an older LaunchAgent still selected a prior helper; the explicit backed-up service switch restored the Tauri UI and its existing projects. See [same-account validation](tauri-same-account-service-switch.md). A separate clean-account or clean-target installation has not yet occurred. The prototype bundle ID and display name remain in this candidate. An unsigned run cannot establish Gatekeeper behavior for a signed/notarized release; if macOS blocks launch, record the message without weakening system security.

## Hermetic bundle identity — 3 December 2026

On the arm64 macOS development host, `npm run tauri build -- --bundles app` produced `apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app`. `PlistBuddy` reported `CFBundleName=Hermetic`, `CFBundleDisplayName=Hermetic`, `CFBundleExecutable=hermetic-desktop`, and `CFBundleIdentifier=com.hermetic.operator`.

`./scripts/package-tauri-macos-zip.sh` rebuilt that app and passed `verify-tauri-macos-zip.sh`: the ZIP checksum and extraction, bundle metadata, Mach-O executables and macOS 13.0 minimum, system-library paths, unsigned status, and disposable helper smoke all passed. Artifact: `.build/tauri-release/Hermetic-Tauri-0.1.0-macos-arm64-unsigned-20261203T051603Z.zip` (11 MiB), SHA-256 `3da4d975cf7b1c403b5b83490106232f6f1d36f6d4c7bab124434cad3db86fdc`. It has adjacent checksum and manifest files; the source state was modified during this local build.

`sh ./scripts/test-tauri-managed-upgrade.sh` passed outside the repository sandbox using a disposable fake-secret LaunchAgent and runtime: fresh install, helper upgrade, blocked active/pending work, rollback, tamper refusal, and repeat attach. The service's historical LaunchAgent label was retained to recognize existing local installations. The bundle ID change can alter macOS app/Keychain identity behavior and still needs signed two-build and clean-account testing before release. No real user data was selected by the fixture.
