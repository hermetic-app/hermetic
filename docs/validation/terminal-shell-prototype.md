# Stage 01 terminal and shell prototype validation

Date: 19 October 2026  
Target: arm64 macOS 26.3.1 (build 25D771280a)

## Tested components

| Component | Exact tested input |
| --- | --- |
| Rust | rustc/cargo 1.90.0; `libc` 0.2.186; `sha2` 0.10.9; `tempfile` 3.27.0; `base64` 0.22.1 |
| Shell | Apple `/bin/bash` 3.2.57, interactive, `--noprofile --norc` |
| Native toolchain | Swift 6.3.3, Xcode 26.6, macOS SDK 26.5 |
| Ghostty evaluation | v1.3.1, commit `332b2aefc6e72d363aa93ab6ecfc86eeeeb5ed28` |
| Renderer prototype | SwiftTerm v1.99.0, commit `2dad6a1e516f755bed77cf9bbd09455062f54758`, plus the committed access-level patch |

SwiftTerm transitive revisions are recorded in `prototypes/macos-terminal/Package.resolved`. The generated application is unsigned and local-only.

## Prototype gates

| Gate | Outcome | Evidence |
| --- | --- | --- |
| P1 — terminal ownership | **Passed with a verified equivalent, not Ghostty.** | The AppKit harness rendered a controller-owned real Bash PTY through SwiftTerm. Visual checks showed Unicode (`Καλημέρα 世界 🚀`), alternate-screen entry/restoration, live full-screen resize, a real `less` pager, visible drag selection, keyboard gating, and a DSR reply delivered on the protocol path. Ghostty v1.3.1 failed the required external-PTY API assessment, so ADR 0002 selects the replaceable fallback. |
| P2 — persistent execution | **Passed.** | One real-PTY test sourced 26 separate exact fixture files. Export, cwd, function, shell variable, umask and pipefail state persisted; heredoc, quoting, multiline loop, Unicode and pipelines behaved as Bash reported. Expected final statuses were 1, 1, and 7 for pipefail, explicit final failure, and top-level return. Every nonzero result blocked the next dispatch until explicit resume. A second controller did not inherit the first controller's export. |
| P3 — adverse shell behavior | **Passed for the named cases.** | Tests and the 26-block run exercised `exit`, `exec`, `set -e` shell loss, `set -u`, traps, global redirection, closed fd 9, fake prompt/control text, background output, stopped Bash, SIGINT, explicit SIGTERM, and explicit SIGKILL. Lost control and process replacement produced unknown plus shell-exit events, never completion, retry, or advancement. |
| P4 — interactive control | **Passed for read, no-echo, pager, signals, background output, queued gate changes, and resume.** | Automated tests rejected disabled human input without logging its bytes, allowed a distinct protocol reply during an active read, rejected a late idle protocol reply, completed a synthetic no-echo read, invalidated a queued write by epoch, and required resume. In the AppKit pager check, `q` was rejected while disabled, accepted only after manual enable, and closing manual mode blocked Demo until Resume. Ctrl-C completed `sleep` with status 130; an INT-ignoring loop required separately requested termination/escalation. |

## Reproducible checks

| Command/procedure | Outcome |
| --- | --- |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo test --offline --locked --package hermetic-shell -- --test-threads=1` | Passed: 14 real-PTY integration tests plus 1 step-integrity fault-injection test. |
| `RUSTUP_TOOLCHAIN=stable-aarch64-apple-darwin cargo clippy --offline --locked --package hermetic-shell --all-targets -- -D warnings` | Passed. |
| `cargo run --locked --package hermetic-shell --example validate` | Passed: all 26 fixture names and exact statuses printed; nonzero attempts required resume. |
| `make setup-terminal-prototype` | Passed; exact SwiftTerm commit verified and one-line patch applied. Network is required on a fresh checkout. |
| `make build-terminal-prototype` | Passed; Rust bridge, SwiftTerm, AppKit executable, and unsigned local app bundle built. |
| Manual AppKit sequence: Demo → select/copy → Restore → Pager → type `q` disabled → enable manual input → type `q` → disable → attempt Demo → Resume → Demo → full screen | Passed for visible rendering, selection, pager, disabled/enabled keyboard gate, explicit resume, protocol reply, alternate screen, Unicode and resize. The selection was visibly highlighted and Copy was invoked; clipboard contents were not read back to avoid inspecting a user-global clipboard. |

## Contract established

`ShellController` is the only PTY reader/writer. Its bounded command/event queues carry dispatch, manual state, human input, protocol replies, resize, interrupt, terminate, force-kill and shutdown operations. Events report readiness, sequenced PTY bytes, correlated attempts, unknown reasons, shell exit, gate epochs, byte counts (never human byte contents), resize and signals.

Completion records are bounded control-channel frames, not terminal text. Attempt source lives in a private mode-0700 temporary directory as a mode-0600 file and is hash-verified before the controller writes the top-level `source` command. Dispatch before readiness, during an attempt, after nonzero completion, or pending manual resume returns `NotReady`; it is never buffered for a child program to consume.

## Limits

- The renderer bridge and AppKit window are disposable prototypes. They do not use the Stage 00 C ABI, persist transcripts, parse Markdown, or authorize submitted runbooks.
- SwiftTerm required a one-line API visibility patch. Ghostty remains unsuitable until its supported embedding API accepts an externally owned PTY and exposes the required input/capture split.
- Copy used SwiftTerm's real selection and copy action, but the test deliberately did not read the global pasteboard back. Editor behavior was not separately run because the gate calls for pager or editor and `less` was exercised.
- Echo is application/TTY behavior. Controller source-injection lines and DSR bytes can be visible; no claim is made that arbitrary interactive input or terminal replies are secret or visually suppressed.
- Tests ran only on arm64 macOS 26.3.1 and Bash 3.2.57. The app is unsigned; no packaging, minimum-system, clean-machine, accessibility, sustained-load, or release claim is established.
