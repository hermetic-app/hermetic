# Stage 05 native operator UI validation

Date: 24 October 2026  
Target: arm64 macOS 26.3.1, Xcode 26.6, Swift 6.3.3, Rust 1.90.0

## Automated coverage

- Strict workspace Clippy and Rust tests cover schema migration 4, navigation projections, review acknowledgement without version mutation, retained annotations, approval binding, manual-input controller gating, capture, recovery, and the existing real-PTY engine boundaries.
- Swift tests cover exact ordered approval scopes, approval invalidation after a version change, keyboard/paste denial while manual input is closed, explicit disable/resume, new-run gate reset, retry/restart distinction, accessible partial-state labels, and close disposition with live runs.
- The macOS smoke path builds the operator bridge and unsigned `.app`, runs the foundation C ABI probe, runs Swift tests, and starts a fresh bridge against a temporary fake-secret fixture.

## Native fixture walkthrough

The unsigned `.app` was launched with `HERMETIC_FAKE_SECRETS=1` and isolated database/capture paths. Accessibility inspection verified project/session/runbook navigation, two immutable versions, review status, exact step text, environment name and literal/secret flag presentation, selected version/revision/host/shell/cwd/scope settings, and keyboard-reachable controls.

The changed version's command-focused comparison visibly identified only the changed `verify` command. The version was marked reviewed, a whole-run approval produced three successful attempts, cwd changed from the repository to `/tmp` across the retained attempts, and capture remained healthy. Manual input changed the engine to `paused_manual`; disabling it exposed the explicit Resume control; Resume returned advancement to `awaiting_approval`; the retained manual interval count became one. A run annotation appeared in the immutable history alongside attempts and events. Explicit Finish transitioned the run to `finished`.

A new run was started and a window-close attempt displayed the two explicit choices `Keep Open` and `End Runs and Quit`; `Keep Open` preserved the live run and window. No personal or credential data was captured, and no screenshot is committed.

## Bounded and adversarial boundaries

- Live display bytes are masked in the engine before entering an 8 MiB bounded queue. The UI labels dropped older live-view bytes; encrypted capture remains authoritative.
- History text is bounded at 2 MiB in the view while database evidence remains unchanged.
- Source is displayed as inert plain text. The app does not render HTML, fetch remote assets, accept terminal-driven privileged actions, or use the global pasteboard for terminal clipboard storage.
- Keychain denial and missing-key behavior, large encrypted capture, terminal resize, paste/controller races, storage failure, interruption, and unknown completion remain covered by Stage 01/03/04 engine tests; Stage 05 tests exercise the view state that represents those boundaries.

## Limitations

- This is an unsigned development `.app`; signing, notarization, minimum-version matrix, and distribution are Stage 08.
- Accessibility traversal and the safe fixture were exercised on one arm64 macOS target. Automated UI screenshots are intentionally absent.
- Masking is best effort for exact known values and does not cover arbitrary transformed or encoded representations.
