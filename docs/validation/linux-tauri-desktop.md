# Linux Tauri desktop validation

Tested on Ubuntu 24.04.4 LTS arm64 with WebKitGTK 2.52.6, systemd 255.4, GNOME Keyring 46.1, and the pinned Rust and frontend dependencies.

Use an active systemd user session with the Linux Tauri development libraries and the [isolated keyring fixture prerequisites](linux-secret-service.md). The tested host installed `libwebkit2gtk-4.1-dev`, `libxdo-dev`, `libayatana-appindicator3-dev`, and `librsvg2-dev`. [Tauri Linux prerequisites](https://v2.tauri.app/start/prerequisites/#linux)

From the repository root:

```sh
cd apps/tauri
npm ci
env CARGO_PROFILE_DEV_DEBUG=0 npm run tauri build -- --debug --no-bundle -- --locked
cd ../..
./scripts/run-tauri-linux-fixture.sh
```

The fixture seeds a disposable operator database, runs a separate D-Bus keyring, and starts the Tauri executable. The app's first operator read starts the transient systemd service. The launcher stops the unit and removes the disposable keyring and app data on exit. For a virtual X11 display, use `xvfb-run -a -s '-screen 0 1440x920x24' env GDK_BACKEND=x11 ./scripts/run-tauri-linux-fixture.sh`.

| Check | Result |
| --- | --- |
| Open the seeded runbook, inspect changes from its parent, and mark the version reviewed. | Passed in the native WebKitGTK window. |
| In **Steps**, use **Demo local** and `/tmp`, prepare the run, and approve all three steps. | Passed. Each attempt exited 0. The live xterm view showed `mode=reviewed`, `state ready`, and `verified cwd=/tmp`. |
| Select **Finish run** and open **Retained output** in Run history. | Passed. The finished run exposed 419 bytes of retained capture. |
| Kill only the fixture unit's main process with SIGKILL, wait for systemd to report a new PID, then refresh and reopen **Retained output**. | Passed. The window reconnected and decrypted the same 419 bytes from the finished run. |
| Open the environment selector and pair an MCP client with the demo project grant. | Passed. The selector and its choices were readable. The generated configuration pointed to the Linux MCP executable and owner-only credential file. Using that configuration, the MCP sidecar returned the granted demo project. |

The test used Xvfb and a local unpackaged executable. Wayland, managed helper upgrades, generic Linux distribution packages, and all-platform acceptance remain unverified.
