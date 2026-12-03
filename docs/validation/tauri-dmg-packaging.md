# Tauri macOS DMG packaging

Date: 3 December 2026. Target: arm64 macOS development host. The artifact is a local CI packaging candidate, not a signed or notarized release.

`scripts/package-tauri-macos-dmg.sh` builds the Tauri app by default, or accepts `--app` to package an existing `Hermetic.app`. The script copies the app, an `/Applications` symlink, a checked-in background PNG, and a Finder `.DS_Store` layout into a temporary source tree. `hdiutil` creates a compressed HFS+ image without launching Finder. `scripts/verify-tauri-macos-dmg.sh` checks SHA-256, image integrity, mounted app/helper executables, bundle identity, shortcut, background, and layout file.

| Check | Result |
| --- | --- |
| `sh -n scripts/package-tauri-macos-dmg.sh scripts/verify-tauri-macos-dmg.sh` | Passed. |
| `./scripts/package-tauri-macos-dmg.sh --app apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app` | Passed; verified the packaging-only path. Sandbox execution could not create a device, so this ran with macOS disk-image access. |
| `./scripts/package-tauri-macos-dmg.sh` | Passed; `npm ci`, TypeScript/Vite, bundled Rust helpers, Tauri app build, DMG creation, checksum, `hdiutil verify`, and mounted-content verification completed. |
| Finder inspection of the generated read-only DMG | Passed on this host. The saved window opened at the artwork size with the Hermetic app icon, visible Applications drop target, arrow, instruction, and dark green theme. The final DMG was detached after inspection. |

Full-path artifact: `.build/tauri-release/Hermetic-0.1.0-macos-arm64-20261203T061426Z.dmg`. Its adjacent `.sha256` and `.manifest.txt` record the checksum and build metadata. The default script did not sign or notarize the app or disk image, and no clean-account Gatekeeper test was run. The Finder layout was generated once on a writable Hermetic volume and checked in as `apps/tauri/dmg/layout.dsstore`; future layout or background changes need a mounted Finder check. Signing, notarization, stapling, and clean-target validation remain release work.
