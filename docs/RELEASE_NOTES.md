# AlphaDocs 0.1.17

- Automatic English spelling correction is on by default, with a conservative adjustable score threshold of 95/100. Local learning remembers accepted corrections and Undo; Preferences includes off, learning and reset controls.
- Background recovery keeps the last 30 local copies per document, about every 10 seconds while editing, including unnamed documents and every content tab. Recovery works independently of 30-second idle autosave.
- Startup recovers newer valid copies after an interruption. Version history includes previous recovery copies. Older or corrupt pre-recovery files are retained, and trashed documents stay in trash.
- Delayed background copies cannot replace a newer manual save. Startup reuses validated document snapshots.

Recovery protects completed checkpoints; edits made since the last checkpoint can still be lost during a sudden interruption. See [large-document and recovery QA](https://github.com/AlphaWorkroom/AlphaDocs/blob/main/docs/QA_STAGE40.md) for tested scenarios and limits.
