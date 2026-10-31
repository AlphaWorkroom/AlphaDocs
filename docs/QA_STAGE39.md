# Stage 39 — long documents and tables

31 October 2026. Source version 0.1.16. Completion criteria: exercise 25 genuinely long table documents through full UI frames; verify measured pagination and last-cell input, Find/Replace and Undo, native/DOCX content round trips; run the normal test suite and strict Clippy; inspect the Windows native release. Synthetic isolated profiles only. No real documents, clipboard, microphone or physical printer jobs are used.

## Workload and performance

Each document contains four 125-row, five-column tables: 2,500 cells, approximately 110,008 words and 500 measured pages. Twenty-five documents total 62,500 cells and 12,500 pages. The release UI-frame probe opens all 25, visits each, measures two full frames per switch, measures settled idle frames, edits the final cell and verifies Undo restores the original document.

Release probe: cold switch median 173.40 ms, cold switch p95 204.20 ms, idle p95 1.27 ms, final-cell input 15.03 ms. Process private-memory peak sampled every two seconds was 476,758,016 bytes (454.67 MiB). Autosave, update checks, automatic table calculation and background proofing were disabled in the probe and isolated native profile to separate UI/layout work from asynchronous services. This probe excludes a native graphics device and is not total desktop-app memory or a sustained production workload. An earlier debug baseline is retained locally but is not a valid release-speed comparison.

The native Windows release opened the same 25-document profile, reached page 500, selected its final table row, found and replaced 10,000 matches, then restored them with one Undo. Homepage cards wrapped and showed accurate table previews. All sampled process states reported responsive. Private allocation was approximately 828–872 MiB before Replace All and plateaued around 1,162 MiB afterward, including Undo and graphics/driver allocations. No continually growing leak or whole-PC crash was reproduced in this bounded test; memory remains material for this workload. A 1,200 MiB / 240-second safety watchdog bounded the session. These observations do not establish enterprise certification or long-running leak freedom.

## Corrections

- Homepage preview layout stops after the first measured page instead of laying out every row. Offscreen previews are skipped. Cached word counts avoid whole-document scans per frame.
- Session restoration reuses copy-on-write library snapshots instead of independently decoding the same document again.
- Find prepares the query and grapheme boundaries once, removes per-position string allocation, and caches results by document, revision, query and case setting. Coalesced query input and Enter use the new query.
- Replace All builds each edited paragraph in one pass while preserving styles, annotation transforms and one-step Undo. Its viewport follows the resulting caret. Native QA caught a stale toolkit scroll animation overriding the explicit destination: the new UI-frame regression reproduced the failure at offset 566,011 points. Caret navigation now reasserts the measured destination without an animated target and requests a repaint. Find does not prefill from rectangular table or oversized selections.
- Background proofing cancels obsolete document/revision work and stops when suggestions are disabled. Cancellation is checked throughout scanning.

## Interchange and regression scope

A separate 500-page fixture retained every table cell's text, row/column counts, shading and tested bold style through native save/load and DOCX export/import. Native round trip was 298.39 ms; DOCX adapter round trip was 966.43 ms in a debug build. These adapter timings do not measure Microsoft Word or ONLYOFFICE, and the synthetic fixture is not evidence of universal DOCX fidelity.

Automated checks also cover Unicode boundaries, annotation transformation, cached Find invalidation, stale proofing cancellation, measured first-page equivalence, last-cell hit testing and independent document state. Existing feature, table gesture, scrollbar, theme, clipboard and interchange regressions remain part of the full suite. Unsupported advanced features remain documented in EDITOR_COMPATIBILITY.md and PRODUCT_REQUIREMENTS.md. Mac/Linux runtime behavior and external Office visual fidelity are not verified by this Windows pass.

Final checks: 295 library tests, 3 speech-worker tests and 5 compatibility integration tests passed, zero failures. Seven library probes are intentionally ignored in the ordinary run; the long-table performance and interchange probes were run separately as described above. The existing hardware graphics check remains separately gated. Strict all-target/all-feature Clippy and rustfmt passed. After the final navigation correction, the complete library suite was rerun; unchanged speech/integration results were reused.

The final optimized Windows executable was rebuilt and launched. A second 10,000-match Replace All from page 500 reached the first table row on page 1; native evidence confirmed section 0 / row 0. Local evidence and logs: qa/stage39 (ignored by Git), including the final executable hash. This verifies the local release build; CI packages/publication are separate gates.

Native Light and Dark table/homepage captures were inspected. Dragging the Dark homepage scrollbar moved through the document grid correctly, with readable titles, counts and table previews. The computer-use session was reset when each native session ended.
