# Tauri window-size restoration — 2 December 2026

Target: arm64 macOS, Rust 1.100.1, Tauri 2.12.7, `tauri-plugin-window-state` 2.4.1. Local unsigned app bundle.

The first implementation registered the plugin inside `Builder::setup`. Tauri creates windows declared in `tauri.conf.json` before that callback. The plugin's `on_window_ready` hook therefore missed `main`; the prior state file contained `{}` and the configured 1440×920 size reopened each time.

The corrected app registers the plugin on `Builder` before `.run()`. It persists `StateFlags::SIZE` only; position, maximized state, and visibility are not restored. The configured initial 1440×920 and minimum 900×650 dimensions remain.

Validation:

1. `cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml --all -- --check` passed.
2. `cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --locked -- -D warnings` passed.
3. `npm run tauri build -- --bundles app` passed and produced the unsigned macOS `.app`.
4. Launched the bundle with a disposable `HOME`, runtime root, and fake secrets. The initial window was 1440×920. Resized it to 1200×760 and quit normally. The disposable `.window-state.json` contained a `main` record with width 1200 and height 760. Relaunched with the same disposable home; the window appeared at 1200×760. Quit again, booted out the disposable LaunchAgent, and removed the temporary home.

The normal account's existing window-state file was not modified by this test. Its previous empty state will be populated after the user runs and quits the corrected bundle.
