# Linux systemd user supervision

Tested on Ubuntu 24.04.4 LTS arm64 with systemd 255.4 and GNOME Keyring 46.1.

The bridge's `--ensure-service ROOT` entry point starts or attaches to a transient user unit for the canonical private runtime root. It installs a content-addressed executable, checks that the unit matches the helper and keyring session, then verifies the operator socket belongs to the unit's main PID and passes the authenticated protocol probe. An incompatible loaded unit is rejected. The same user manager supervises the process after the launcher exits. The unit uses systemd 254 or later for literal command arguments. [systemd-run](https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html)

Run `./scripts/test-linux-secret-service.sh --supervised` from a Linux user session with a running systemd user manager and the [keyring fixture prerequisites](linux-secret-service.md). This uses a disposable runtime root and D-Bus keyring session. The fixture stops its transient unit before removing the runtime files.

| Check | Result |
| --- | --- |
| Invoke the launcher twice for the same private root. | Passed. Both calls authenticated to the same main PID. |
| Request a different secure-store mode for the same loaded unit. | Passed. Startup rejected the incompatible unit and preserved its PID. |
| Execute an approved Bash step, disconnect the client, and retrieve the retained page. | Passed. The bridge outlived the launcher and client connections. |
| Kill the unit's main process with SIGKILL, wait for a replacement PID, then reconnect. | Passed. Systemd restarted the bridge without another ensure call. Durable events survived and the retained page matched the pre-crash page. |

The fixture used the real systemd user manager on one development host. The keyring daemon remained alive throughout the bridge restart. Login and logout behavior and other Linux targets remain unverified.


## Managed helper upgrades

On launch, the desktop checks whether the current transient unit matches the bundled helper. To switch a verified older helper, the supervisor checks its executable, argument list, and authenticated socket identity. A SQLite write reservation protects the idle check through service stop. Active runs and unfinished receipts or cleanup jobs defer the switch. The app keeps talking to the old helper and rechecks periodically.

Before starting the replacement, Hermetic saves a private database and data backup under the runtime root. If the replacement fails startup, Hermetic restores the database and relaunches the previous helper. The isolated `./scripts/test-linux-secret-service.sh --supervised` fixture covers deferral, the switch, and rollback on Ubuntu arm64. A complete APT upgrade on a separate machine remains unverified.
