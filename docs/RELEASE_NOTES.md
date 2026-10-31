# AlphaDocs 0.1.16

- Faster long-document homepage previews: measure the first page, skip offscreen cards and reuse word counts.
- Startup reuses shared library snapshots when restoring open documents.
- Find reuses valid results and searches Unicode text with fewer allocations. Replace All batches paragraph edits, preserves one-step Undo and brings the resulting caret into view.
- Find keeps usable queries when a whole table row or oversized selection is selected.
- Background spelling checks cancel obsolete work after document changes and stop when disabled.

Validation includes 25 synthetic documents with 500 pages and 2,500 table cells each, last-cell editing/Undo and a large native/DOCX round trip. See [QA results and limitations](https://github.com/AlphaWorkroom/AlphaDocs/blob/main/docs/QA_STAGE39.md).
