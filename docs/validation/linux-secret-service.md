# Linux Secret Service validation

Tested on Ubuntu 24.04.4 LTS arm64 with Rust 1.100.1, Bash 5.2.21, and GNOME Keyring 46.1.

Run `./scripts/test-linux-secret-service.sh` with `dbus-run-session`, `gdbus`, `gnome-keyring-daemon`, and Python 3 installed. The script builds the test binary, then runs it on a separate D-Bus session with a temporary keyring, private runtime paths, and a synthetic keyring password. The fixture removes its temporary files after the session.

| Check | Result |
| --- | --- |
| Store a synthetic environment secret and execute an approved Bash run over the authenticated operator socket. | Passed. The agent-facing environment descriptors omitted the value, and the operator retrieved the retained transcript. |
| Kill the bridge, start a new process against the same fixture, and read the same retained page. | Passed. The returned page matched before and after restart. |
| Delete the fixture master key and restart against existing encrypted records. | Passed. Startup reported the missing item and left it missing. |
| Lock the isolated default collection and restart. | Passed. Startup reported a locked collection. |
| Start with an unreachable session bus using the regular socket regression suite. | Passed. Startup reported the store was unavailable and created neither the operator socket nor its credential. |

The adapter uses an encrypted Secret Service session and the persistent default collection. A fresh store can provision a key. Existing encrypted records require access to the original key, so a deleted key cannot trigger silent replacement. Other providers, provider-denied authorization, keyring daemon restart, and desktop integration remain unverified. The [systemd supervision fixture](linux-systemd-supervision.md) covers automatic bridge restart. [Secret Service specification](https://specifications.freedesktop.org/secret-service/latest/) · [Rust client](https://docs.rs/crate/secret-service/5.2.0)
