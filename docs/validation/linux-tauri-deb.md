# Ubuntu arm64 Debian package

The unsigned local candidate was built and exercised on Ubuntu 24.04.4 LTS arm64. It requires glibc 2.39 or later, systemd 254 or later, WebKitGTK 4.1, GTK 3, Bash, and a systemd user session with an unlocked persistent Secret Service collection. The package recommends GNOME Keyring. APT resolves its declared runtime libraries. [Tauri Debian packaging](https://v2.tauri.app/distribute/debian/)

## Build and verify

From the repository root on the Ubuntu arm64 build host, use the pinned Rust and Node tooling and the [Linux Tauri development prerequisites](linux-tauri-desktop.md). The verifier also uses `dpkg-deb`, `desktop-file-validate`, and `readelf`.

```sh
./scripts/package-tauri-linux-deb.sh
./scripts/verify-tauri-linux-deb.sh .build/tauri-release/Hermetic_0.1.0_arm64.deb
```

The build runs `npm ci`, builds the native app and both sidecars, verifies the Debian archive, and emits the package and adjacent SHA-256 file under `.build/tauri-release/`. The verifier checks the desktop entry and icon, executable types and modes, native architecture, declared dependencies, and glibc symbol requirements.

## Install and exercise

On an Ubuntu 24.04 arm64 desktop, from the repository root:

```sh
sudo apt install ./.build/tauri-release/Hermetic_0.1.0_arm64.deb
```

Open **Hermetic** from the desktop menu. A fresh profile starts with an empty project list and starts the packaged user service on its first operator read. To use the installed app with a seeded runbook and a disposable keyring, run `./scripts/run-tauri-linux-fixture.sh /usr/bin/hermetic-desktop` from this repository.

## Updating the local candidate

For a replacement build with the same Debian version, reinstall it with `sudo apt install --reinstall ./Hermetic_0.1.0_arm64.deb` from the directory containing the file. Reopen Hermetic afterward. The desktop manages the idle helper switch. See the [systemd supervision and upgrade checks](linux-systemd-supervision.md).

## Validation on the build host

| Procedure | Result |
| --- | --- |
| Build and repeat checksum and archive verification. | Passed. The archive contained root-owned `hermetic-desktop`, `hermetic-operator-bridge`, and `hermetic-mcp` executables, the desktop entry, and its icon. |
| Simulate APT installation and unpack with `dpkg --root` into an empty temporary package root. | Passed. Dependencies resolved on the host and dpkg unpacked the package with root-owned, mode-0755 executables. |
| Launch the installed desktop entry with `gio launch` under Xvfb and start with an empty XDG data root and isolated GNOME Keyring. | Passed. The window connected to the transient user service, and the running helper matched the installed binary by SHA-256. |
| Pair a disposable MCP client in the installed window and run its configured MCP executable. | Passed. The installed sidecar initialized and returned the empty project page expected for the fresh profile. |

The isolated package root used the build host's runtime libraries and user manager. A separate clean-machine install, Wayland, other architectures, and package upgrades remain unverified.
