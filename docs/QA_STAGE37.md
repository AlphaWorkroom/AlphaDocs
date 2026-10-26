# Stage 37 — recent-preview startup panic

26 October 2026. Installed Start-menu executable confirmed version 0.1.13. Launch through the native computer-use tool failed to expose a window. A redirected diagnostic launch exited 101 and reported `FontFamily::Name("System-ID(...)") is not bound to any fonts` from epaint. No new GPU crash was recorded. The previous headless graphics check did not exercise document previews.

Root cause: font preparation stored newly requested definitions immediately, while egui activates those definitions on the next rendering pass. A later recent-document preview in the same pass saw the requested font as registered and proceeded to measure it before activation. Preparation now tracks the registration pass and keeps subsequent same-pass requests deferred. Definitions remain context-local, lazy-loaded and merged; source font names and document content are unchanged.

Regression checks cover repeated requests for the same newly discovered system face and full homepage frames with six previews sharing a system face. Both targeted tests passed. Native Windows testing used an isolated profile with 12 copied library documents and disabled autosave/update/discovery. The fixed application displayed its recent previews, opened a copied document, created a blank document and accepted typing. Screenshots and diagnostic output remain local under qa/stage37; user document contents are not published. The original profile/documents were not changed or deleted. No clipboard, microphone or physical print access was used.

Version 0.1.14. Complete tests, strict Clippy and release verification are recorded on completion.

Complete local checks: 286 library tests, three speech-worker tests and five compatibility tests passed; four existing library ignores and one explicitly hardware-dependent graphics ignore. Strict all-target/all-feature Clippy, rustfmt and whitespace checks passed. Fixed native test process closed normally. Public packages remain pending.
