# Tauri historical retained output — 29 November 2026

Run history reads retained capture through the operator-only `masked_transcript_page` protocol 2 request. Pages use a 32 KiB raw-byte cursor, bounded encrypted chunk reads, and known-secret context on both sides of the page. The webview decodes masked bytes as neutral text and loads another page when the scroll view reaches its bottom. Steps now uses the same disclosure after a run finishes; see TAURI-064 below.

## Paged output — TAURI-056

`cargo test -p hermetic-engine --lib` passed the page-boundary masking test. `cargo test -p hermetic-engine --test secure_capture sustained_capture_is_ordered_and_memory_and_io_faults_are_bounded` passed the bounded range read assertions. `cargo test -p hermetic-engine --test secure_capture retained_output_pages_reconstruct_capture_beyond_the_first_page` reconstructed a capture longer than one page and matched the complete masked transcript. `cargo test -p hermetic-engine --test operator_socket authenticated_service_survives_frontend_disconnect_and_polls_run` passed the authenticated page read and past-end rejection checks.

`npm run format`, `npm run format:check`, and `npm run tauri build -- --bundles app` passed on arm64 macOS. In a disposable packaged result fixture, finishing the synthetic run and opening Run history showed **Show output**. Opening it showed all 184 retained bytes; hiding removed the output text. A separate `--long-output` fixture captured 50,169 bytes. Run history initially showed 32,768 of 50,169 retained bytes, and scrolling reached 50,169 of 50,169. Both fixtures exited with code 130 after observation and removed their temporary roots. Only known synthetic fixture steps executed; no normal-account runbook was touched.

The bundle is unsigned. The CSS button polish was rebuilt after the UI observations but was not separately rechecked in a fixture. Linux and Windows UI were not tested. Very large captures can grow the webview's decoded text in memory; page virtualization remains a future improvement.

## Disclosure container — TAURI-057

The Run history retained-output view now uses the same native `details` summary pattern as Event timeline. It starts closed. Opening the summary loads the first page; closing it clears the local decoded text and cancels an in-flight page by generation. Selecting a different run remounts the disclosure closed.

`npm run format`, `npm run format:check`, `npm run tauri build -- --bundles app`, and `git diff --check` passed on arm64 macOS. In the packaged disposable result fixture, Run history initially showed **Retained output · View capture** with an off accessibility state and no output body. Opening the summary showed all 184 retained bytes and the captured fixture line; closing it returned the summary to off and removed the output body. Event timeline remained a separate closed disclosure below it. The fixture exited with code 130 and its temporary root was removed. No Rust protocol or capture behavior changed in this slice.

## Reused in finished Steps runs — TAURI-064

Steps now mounts `HistoricalTranscript` only when its selected run reaches the `finished` lifecycle. The component still begins closed, pages the full retained capture when opened, and clears local text on close. Run history continues to use the same component for finished and interrupted runs. See [Steps validation](tauri-steps-workflow.md#finished-run-retained-output-in-steps--29-november-2026) for the packaged active-to-finished UI check.
