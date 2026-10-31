# AlphaDocs 0.1.15

- Reduced memory used by document text and undo snapshots by sharing repeated character formatting with copy-on-write updates. Formatting, native files and external formats retain their existing representations.
- Closing the last document releases its editor and undo history. Document switching also releases stale measurement and text caches immediately.
