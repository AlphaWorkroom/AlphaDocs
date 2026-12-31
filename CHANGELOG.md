# Changelog

## 0.1.21

- **Offline dictionary and thesaurus** — Select a word, right-click **Look up word and synonyms**, then choose a suggestion to replace it. AlphaDocs keeps the text formatting and supports Undo. Open **Tools → Dictionary** for definitions, examples where available, synonyms, antonyms and related words.
- **Word finder** — Search descriptions, letter patterns, anagrams, rhymes and similar sounds. Filter by word class or length and prioritise frequent words. Pronunciations use US English ARPAbet. Reverse lookup matches words in definitions.
- **Optional extended dictionary** — Open **Tools → Preferences → General** to download historical definitions and word origins from Webster’s Unabridged Dictionary (about 29 MB). After installation, dictionary searches work offline. Online lookup remains a separate, explicit action.
- **Spelling and word counts** — Expanded vocabulary for names, fabrics, literary terms, place names and abbreviations. The status bar shows selected words and totals across tabs. Turn on **View → Show current page word count** for the page containing the cursor.
- **Appearance** — Aligned the homepage buttons and added a checkmark beside the selected theme.

## 0.1.20

- **Recently used fonts** appear at the top of the font menu. AlphaDocs remembers your last five choices across sessions, including fonts picked for text boxes and shapes.
- **Edit** and the right-click menu now offer **Paste with formatting**, **Paste without formatting** and **Paste text only**. Use Ctrl+Shift+V (Cmd+Shift+V on Mac) to match the surrounding text and keep embedded pictures. Pictures keep their crop and reset to default sizing, placement and effects.
- Fixed a cross-platform test that confused Windows Control-click with Mac Control-click. The test now checks that Command-click opens a link once and Control-click opens the Mac context menu.

## 0.1.19

- **Nearby sharing** now lists this computer’s available Wi-Fi and Ethernet networks. Use **Refresh** after changing networks. AlphaDocs checks the address before enabling visibility and lets you retry if discovery fails.
- **Autocorrect** waits for Space or Enter so an apostrophe no longer interrupts words like “couldn’t”. Common typos and a standalone lowercase “i” are corrected as you type.
- **Tools → Preferences → Spelling and grammar** now offers Australian, British and American English. The choice applies to offline spelling, grammar review and autocorrect. Learned corrections are kept separately for each language.
- **Document tabs** show the document title, filename or opening text. Blank drafts get numbered labels. Scrollbars have their own space alongside the tabs.

## 0.1.18

- Preview print pages and save a PDF on Windows, macOS and Linux. Output starts with the document’s paper size and orientation. Changing preview pages reuses the prepared PDF.
- Added CUPS printer discovery and submission on macOS and Linux, with paper, colour and duplex options when reported by the queue.
- Added Edit → Autocorrect all for offline English spelling and grammar review in the current document tab. Review suggestions in paragraphs and table cells, apply selected corrections together and reverse them with one Undo.

## 0.1.17

- Added default-on conservative English spelling correction for completed typed words, with an adjustable 95/100 minimum score. Ambiguous suggestions, valid words, personal dictionary entries, links and mixed-case names remain unchanged.
- Added local learning from explicitly accepted corrections and undone automatic changes, with independent learning controls and reset in Preferences. Corrections preserve document styles, selection and Undo; stale worker results cannot change a different revision or tab.
- Added independent background recovery copies about every 10 seconds during editing, including unnamed documents and all content tabs, even with idle autosave disabled. Retains 30 recovery generations per document and exposes them in Version history.
- Startup restores newer valid recovery copies while retaining pre-recovery files and ignoring trashed documents. Capture timestamps prevent a delayed backup from superseding a newer manual save. Reused validated documents avoid duplicate startup decoding.
- Added 50,000-, 100,000- and 200,000-word editing, native/DOCX and interrupted-session recovery scenarios.

## 0.1.16

- Homepage thumbnails measure only the first page and skip offscreen cards; recent word counts are reused instead of scanning whole documents every frame.
- Restored open documents share library snapshots instead of decoding the same files twice at startup.
- Find reuses results until the document or query changes, avoids per-character string allocations and preserves Unicode grapheme boundaries.
- Replace All batches changes within each paragraph, retains one-step Undo and scrolls to the resulting caret. Large and rectangular selections no longer fill the Find field with unusable queries.
- Caret navigation supersedes unfinished toolkit scroll animations, keeping the viewport aligned with the document position.
- Background spelling checks cancel obsolete work after document/revision changes and stop when disabled.
- Added long-table pagination, editing, native/DOCX round-trip and bounded 25-document performance checks.

## 0.1.15

- Shared repeated character styles in memory using copy-on-write storage, reducing text and undo snapshot allocations without changing the native schema.
- Released the last closed editor and its undo history, plus stale document view caches on switching.
- Added a bounded 25-document switching stress probe and regressions for style sharing, independent style edits, legacy files and last-tab cleanup.

## 0.1.14

- Fixed recent-document previews measuring a system font before it becomes active, which could close the app during startup. Repeated font requests within one rendering pass now defer until activation.

## 0.1.13

- Added standard HTML and RTF clipboard representations for copying formatted selections to external editors, including semantic headings and lists, tables and self-contained images.
- Windows selects Direct3D 12 instead of OpenGL to avoid Intel OpenGL driver startup crashes. Other platforms retain their existing rendering backend.

## 0.1.12

- Offline speech setup allows five minutes for complete model/runtime transfers instead of aborting after 20 seconds of total download time. Pinned sizes and hashes remain enforced.
- Includes hyperlink and deletion-focus fixes from the unpublished 0.1.11 build. Shift-click selection is covered by additional UI-frame checks.

## 0.1.11 (unpublished)

- Hyperlink context menus start with Open to link and target the link under the pointer.
- Ctrl-click on Windows and Cmd-click on macOS activate a link only when the click completes, avoiding duplicate browser opens.
- Backspace/Delete restore document input when canvas focus has been lost to non-text controls. Editable fields and read-only documents retain their input protections.
- Full format, Clippy and editor test jobs run after publication; native package construction and installer checks still produce valid downloads first.

## 0.1.10

- Includes the homepage card-wrapping correction from the unpublished 0.1.9 build.
- New documents use random 128-bit IDs rather than timestamps, preventing identity and library-path collisions when documents are created within the same clock tick.

## 0.1.9 (unpublished)

- Fixed recent-document cards extending beyond the homepage instead of wrapping into rows. Templates also reserve their full width before wrapping.
- Kept centred content within its available width during window resizing.
- Uses a standard three-part release number so existing updaters can recognise this release.

## 0.1.8

- Windows updates now accept portable and renamed app copies. The verified Setup installs into the normal per-user location, retains the source folder and relaunches the installed app.
- The update window explains where portable copies are installed and how to launch the installed version afterwards.
- Installer verification covers a fresh installation from a renamed portable source, alongside the existing installed-app update and working-directory regression.

## 0.1.7 — 18 October 2026

- Added Select cell alongside Select row and Select column. Cell selection supports copying, formatting, clearing and Undo, including empty cells.
- Table calculation commands sit beside selection commands, above structural edits, so they remain visible in shorter context menus.
- Formula dialogs choose a sum direction from nearby numeric cells, show the target cell and preview the result. Empty header rows no longer cause a misleading default SUM(ABOVE) for numbers to the left.
- Added Preferences → General → Automatically recalculate table formulas. It is off by default; when enabled, edits update dependent formula results in the same Undo operation. Manual Recalculate table remains available.
- Automatic calculations have a bounded whole-table work budget. Invalid inputs leave cached results intact and show a calculation message instead of partially rewriting a table.

## 0.1.6 — 18 October 2026

- Fixed a destructive DOCX import branch that replaced paragraphs containing borders with horizontal rules, discarding their story text. Nonempty paragraphs and empty/nil border overrides now retain text/styles and actual borders/shading.
- Corrected exported OOXML formatting-property ordering, cell-border ordering and mandatory table grids. Full-package Microsoft Open XML SDK validation covers story text, table colours/formulas, editable equations and five basic drawing types.
- DOCX imports preserve text in content-control/custom-XML wrappers, multiple drawings/equations and legacy text boxes. Nested cell text and foot/endnote contents are retained in an explicitly reported flattened form. Unsupported constructs still report limits; this is not full Word layout parity.
- Fixed Windows updates launched from installed shortcuts: both the client and installer leave the installation working directory before renaming it. A disposable production-path test launches the old executable, waits for exit, swaps the installation and validates the new and retained payloads.
- Pinned custom colours now have visible remove buttons. Removing a swatch changes the personal palette, not document styling or undo history.
- Added cell/row/column background fill and border colour/width. Fill-only changes retain individual cell edges; styles survive native/DOCX round trips and render in screen/PDF and supported rich exports.
- Added bounded offline table formulas with references/ranges, positional arguments and common arithmetic/aggregate functions. Shorthand input such as `2+3` is stored as `=2+3` so Word recognises the exported field. Formula edits and explicit whole-table recalculation are undoable; DOCX uses standard Word fields with cached results. Unrecognised imported Word number masks/results are preserved until the user chooses a supported format.
- Added editable LaTeX equations, text boxes, rectangles, ellipses, lines and arrows. Source dialogs provide text/font/colour/fill/border/dimensions; existing drag/resize controls retain editable sources and one-step Undo. DOCX uses standard OMML/WPS; PDF uses vectors. Other rich exports retain pictures and report source loss.
- Editable object changes refresh their preview on live-editing peers without replacing original media assets. This version updates the live-session protocol; both devices must update.
- Added an explicit [editor capability and compatibility audit](docs/EDITOR_COMPATIBILITY.md), including merged-cell, inline-object, advanced-shape, tracked-change and Word-comment limitations.


- Closing Preferences after switching themes, Help, About, word count and other informational dialogs retains the reading viewport and document selection instead of jumping to an offscreen caret. Content-changing dialogs retain their existing caret navigation.
- Full editor frames verify this behaviour in both themes, including personal dictionary, notification, accessibility, comparison and translation dialogs.

## 0.1.5 — 17 October 2026

- Fixed fast horizontal scrollbar drags ending at the vertical scrollbar corner. The scrollbar receiving the press keeps pointer ownership; scrolling preserves the document selection.
- Fast text-selection drags retain their measured press and release positions when Windows coalesces the gesture into one frame, rather than collapsing to a click.
- Save, Save As, Copy and export retain the reading viewport rather than jumping to an offscreen caret. Unhandled keys such as Escape no longer trigger a caret scroll.
- Window resize edges register after the editor panels, preventing the canvas/status area from covering them. Native resizing starts on the press rather than waiting for a drag threshold.
- Custom colour pinning rejects invalid HEX/RGB input, already-pinned colours and a full palette, with an explanatory disabled tooltip. It no longer pins an old preview value after an invalid edit.
- Drawn signatures end their current stroke when the pointer leaves the window or the window loses focus, preventing an unwanted connecting line on return.
- The empty Documents homepage now reflects whether autosave is enabled.
- PDF body text uses the bundled emoji fallback for missing glyphs and keeps joined/modifier sequences together, including variation selectors without duplicate searchable text.
- Closely spaced checklists have separate click regions; checkbox marks fit their measured line height on screen and in PDF instead of touching adjacent marks.
- Opening a missing or invalid document shows a visible error from both Documents and the editor while retaining the current document and original file.
- Added full UI-frame regressions for interrupted signatures, palette validation, save/selection/viewport integrity, window resize gestures and both scrollbar axes across light/dark themes, window sizes and zoom levels.

## 0.1.4 — 17 October 2026

- Fixed native scrollbar pointer ownership so dragging the thumb does not become a document selection. Mouse-wheel scrolling and outline navigation retain their measured scroll geometry.
- Dictionary searches fall back to English Wiktionary when Free Dictionary API is unavailable. Capitalized searches retry the lowercase English entry when needed. Results identify their source and licence; only the explicitly searched word is sent.
- Text and highlight palettes now include a native hue/saturation wheel, brightness rail, HEX/RGB inputs and up to 24 pinned colours shared between both palettes. Applying a colour is undoable; pinning does not edit the document.
- Table context menus select a complete row or column. Copy retains editable cells, formatting applies across the selection, and Delete/Backspace clears its contents in one undoable edit.
- Added a checklist button immediately beside Add comment and a text context-menu action. Selected paragraphs and explicit body-text line breaks become independent checkable items; completed text is dimmed in light and dark themes without changing its stored colour.
- Checklist PDF/printing markers use vectors, preserving checked and unchecked states without depending on font symbol coverage. DOCX uses standard Word checkbox content controls and imports their current checked state, including table cells and every document tab.
- Added local eSignature request and response files. Requests freeze every document tab, assign named fields, accept typed/drawn signatures or a decline, validate returned responses against the original request manifest, and export a completed PDF with a separate signing section and local audit record. Names are self-declared; no hosted delivery or certificate-backed identity verification is provided.
- Added built-in offline English microphone dictation with Start/Stop, input level, partial preview and undoable final insertion. First-use setup downloads the pinned upstream recognition runtime and model separately (about 46–55 MB, depending on platform); no microphone audio or document text is uploaded. Physical microphone checks remain human verification.

## 0.1.3 — 16 October 2026

### Focused fixes

- Autosave waits for 30 seconds without local editing. Each edit restarts the wait; IME composition defers saving. Preferences has a dedicated On/Off Autosave card. Explicit Save, switching and closing retain their existing immediate-save behaviour.
- macOS uses native AppKit traffic lights in the integrated header, with space reserved on the left. Windows/Linux keep their existing controls. Native Mac builds and simulated geometry checks are distinct from physical Mac visual testing.
- The update dialog now downloads a platform installer, shows received/total bytes, verifies its declared size and GitHub SHA-256, and hands off installation/relaunch after saving all open documents. Editing is blocked during the download, with cancellation available. Canonical repository URLs and bounded trusted-host redirects are required; failed verification does not run an installer.
- Windows per-user installations use a themed update helper and retain the old installation for recovery. macOS standard Applications bundles are staged, signature/self-check verified and swapped with a retained backup. Linux DEB installations use normal PackageKit/PolicyKit or pkexec/dpkg authorization; supported user-writable layouts swap validated files. Missing permission/tools or unsupported portable paths produce an explicit error and manual release link. Installation helpers retain failure logs and attempt to reopen the old application on failure; Linux package-database rollback is not claimed.
- Restored native browser-link support, which was omitted from the prior build and caused the old download button to do nothing.
- Added real Noto Sans Math glyph fallback for long/double arrows in both editor and PDF, with exact OFL/source notices. Recognised pasted long-arrow names and numeric arrow references become their actual Unicode symbols. Literal code and unrelated entities stay intact; existing document text is not bulk-rewritten.
- Cache audit is reported separately; no development caches or documents were deleted.

### Page setup and writing tools

- Page setup follows the supplied Pages/Pageless reference, with whole-document scope, page colour, four margin fields, an Advanced section and saved defaults for new documents. Defaults never copy document header/footer text.
- All 11 paper presets are available: Letter, Tabloid, Legal, Statement, Executive, Folio, A3, A4, A5, ISO B4 and ISO B5. Custom dimensions accept 1–200 inches per side, subject to usable margin/column space. Both orientations use measured layout; native files and DOCX retain dimensions.
- Pageless is a continuous measured canvas. Paper settings and page breaks are retained for paged printing/PDF and other page-based exports.
- Tools includes spelling/grammar visibility switches and a personal dictionary editor; word count and online English dictionary lookup have keyboard shortcuts.
- Compare documents creates an independent text report covering all content tabs and table text, with additions/removals and attribution. It is not a tracked-change engine; formatting, objects and comments are excluded.
- Manual citation sources support basic APA 7, MLA 8 and Chicago author-date text and bibliography insertion. Sources survive native/DOCX roundtrips and collaboration; complex sources, live fields and standard Word citation interoperability are not implemented.
- Line numbers count measured body lines continuously or per page, excluding tables and running text. They render in the editor/PDF and use standard DOCX line-number properties. Section numbering and pageless numbering are unavailable; other exports report omitted numbering.
- Online translation is hidden until explicitly enabled in Preferences. Clicking Translate sends document text to MyMemory and creates a separate copy. Free anonymous usage is limited by the provider to 5,000 characters/day. Objects and paragraph styles are retained; inline formatting, links and text annotations reset in the copy. Failures or stale source revisions leave the original intact.
- Preferences adds optional sentence capitalization, smart quotes, link/list detection and editable substitutions. Automatic typing edits stay undoable; pasted/IME text retains its existing path. These typing options are off until enabled.
- Notification settings control nearby offers and daily update checks. Accessibility exposes document text through the native bridge and lets users enlarge the interface; complete rich-text screen-reader and braille navigation are not claimed.
- Voice typing opens platform dictation guidance; AlphaDocs has no built-in microphone/recognition engine. Review suggested edits, verified eSignature requests and linked external objects remain visibly disabled with reasons. Disabled Tools choices keep the popup open.

## 0.1.2 — 15 October 2026

See the [0.1.2 release notes](https://github.com/AlphaWorkroom/AlphaDocs/releases/tag/v0.1.2) for macOS DMGs and shortcuts, nearby live-editing invitations, clearer collaborator badges, Unicode diagram support and proofing improvements.
