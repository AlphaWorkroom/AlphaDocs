# Automatic spelling and recovery reliability

9–10 December 2026 · AlphaDocs 0.1.17. Completion criteria: conservative offline correction and local learning; lossless correction Undo and stale-result rejection; recoverable unnamed documents and unsaved revisions; bounded 50k/100k/200k-word editing/interchange checks; normal automated checks and isolated native Windows verification.

## Spelling

Automatic correction defaults on with a 95/100 minimum rule score. The score is not an empirically calibrated probability. Known common typos score 98; unambiguous one-edit dictionary candidates score 95; explicitly accepted pairs confirmed twice score 99. Valid dictionary words, personal dictionary entries, ambiguous suggestions, URLs, email/hyphenated tokens, formulas and mixed-case names are excluded. English ASCII words of 3–32 characters are eligible; Unicode document text remains unchanged outside the corrected range. Existing documents and pasted/imported text are not bulk rewritten.

Dictionary work runs off the UI thread, with at most one request in flight. Results are checked against document, content tab, revision, selection, editability and IME state. The engine applies a correction transaction, preserving style, annotation transforms and the caret. Undo restores the original spelling; immediate rejection is remembered. Learning uses explicit accepted suggestions and undone automatic changes, stays in local preferences, has a 512-entry bound, and can be disabled or reset. It does not train an online model.

Tests cover old preferences enabling the defaults, thresholds, exclusions, casing, persisted learning and rejection; real input frames verify canvas correction/Undo without changing Find fields; stale revision and viewing results are rejected. Manual spelling and grammar controls retain their existing scope.

## Recovery

Independent recovery is enabled by default. About every 10 seconds while there is changed work, a single worker captures all changed editable open documents through shared snapshots, including inactive content tabs and unnamed documents. Idle autosave remains 30 seconds; recovery works when idle autosave is disabled. Each document retains 30 recovery generations, separate from the existing 30 history snapshots. Version history lists both. Explicit local saves also checkpoint before replacing the library copy.

Every native generation is validated, written to a unique temporary file, flushed and atomically renamed. Unix also synchronizes the containing directory. Startup restores newer valid copies, falls back past invalid backups, preserves pre-recovery bytes and does not resurrect documents in local trash. Capture timestamps prevent a slow old worker result from superseding a newer manual save. Validated library documents are reused by startup, avoiding duplicate decoding. Backup failures remain visible and do not destroy an existing saved file.

Tests exercise unsaved first/second drafts, corrupt latest backup, corrupt library bytes, newer manual saves, bounded retention, an unwritable backup destination, trashed documents, active typing with idle autosave disabled, multiple open documents and both active/inactive content tabs. Tests use explicit temporary roots; none read or write a real profile or system clipboard.

Recovery protects completed checkpoints. It cannot guarantee every keystroke survives a sudden power loss: edits since the last completed checkpoint, or work during a backup failure, can be lost. Recovery/history retention is finite and is not a replacement for an independent device backup.

## Large-document audit

Synthetic manuscripts contain exactly 50,000, 100,000 and 200,000 words. Every fifth block is a two-row/five-column editable table; the largest has 400 tables and 4,000 cells. Default proofing, automatic spelling and recovery preferences remain enabled in UI-frame checks; normal test safeguards isolate worker filesystem writes. Each fixture is saved/reloaded exactly, exported/imported as DOCX with text and block-count checks, measured through full UI frames, edited near the start/middle/end, and restored with Undo. An unsaved revision is checkpointed and recovered with exact native document equality.

| Words | Measured pages | Native save/load | DOCX export/import | Two cold UI frames |
|---:|---:|---:|---:|---:|
| 50,000 | 115 | 195.45 ms | 516.22 ms | 450.21 ms |
| 100,000 | 229 | 349.52 ms | 1,032.88 ms | 108.34 ms |
| 200,000 | 458 | 725.67 ms | 2,048.29 ms | 199.76 ms |

These are debug-build diagnostics, not release latency guarantees. The first fixture includes font/cache warmup. The separate probe completed in 12.57 seconds; sampled private allocation peaked at 161.46 MiB, excluding a native graphics device. A 1,500 MiB / 300-second safety cap bounded the probe. Adapter round trips are not external Microsoft Word/ONLYOFFICE visual verification. Windows checks do not verify macOS/Linux runtime behavior.

Automated checks: 306 library tests, 3 speech-worker tests and 5 compatibility integration tests passed with zero failures. Eight library probes are intentionally ignored in ordinary runs; the new manuscript probe was run separately. The existing hardware graphics test remains separately gated. Strict all-target/all-feature Clippy passed. Test failures during development concerned an offscreen preference control requiring scrolling and an assertion incorrectly reading only the active content tab; both were corrected and the affected/full checks passed.

Local logs, fixture profile, process samples and native evidence are retained under qa/stage40 (ignored by Git). The final optimized Windows build was launched and its outlined confidence field was edited from 95 to 99; the value persisted. Light/Dark preferences, correction on/off and native Space-triggered correction/Undo were verified. With idle autosave disabled, a live recovery copy captured unsaved changes in the 200,000-word manuscript while the library SHA stayed unchanged. The process was forcibly terminated. Restart reported one recovered document; its native bytes exactly matched the checkpoint, the pre-recovery copy matched the original SHA, and the Undo learning choice persisted. Coalesced-word input is covered by a new full-frame regression with one pending worker and one latest waiting request. Test windows were closed and computer-use sessions reset when checks ended. Initial sandbox desktop capture failures were tooling limitations; desktop access resolved them. Final results are recorded in PROGRESS.md. These tests establish the stated scenarios, not a universal guarantee against crashes, corruption or hardware failure.
