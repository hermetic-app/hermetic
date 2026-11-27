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
