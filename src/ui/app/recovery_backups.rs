use super::*;
use std::sync::mpsc::{self, Receiver};
type Results = Vec<(String, u64, Result<(), String>)>;
pub(super) struct RecoveryBackups {
    pending: Option<Receiver<Results>>,
    committed: HashMap<String, u64>,
    last_attempt: Instant,
    #[cfg(test)]
    root: Option<PathBuf>,
}
impl Default for RecoveryBackups {
    fn default() -> Self {
        Self {
            pending: None,
            committed: HashMap::new(),
            last_attempt: Instant::now(),
            #[cfg(test)]
            root: None,
        }
    }
}
impl AlphaDocs {
    pub(super) fn poll_recovery_backups(&mut self, ctx: &Context) {
        if let Some(receiver) = self.recovery_backups.pending.take() {
            match receiver.try_recv() {
                Ok(results) => {
                    for (id, revision, result) in results {
                        match result {
                            Ok(()) => {
                                self.recovery_backups.committed.insert(id, revision);
                            }
                            Err(error) => {
                                self.status = format!(
                                    "Recovery backup failed: {error}. Use Save and check available disk space."
                                )
                            }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => self.recovery_backups.pending = Some(receiver),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.status = "Recovery worker stopped. Use Save to protect your work.".into()
                }
            }
        }
        if !self.prefs.recovery_backups || self.tabs.active.is_none() {
            return;
        }
        let mut sessions = vec![&self.session];
        sessions.extend(self.tabs.tabs.iter().filter_map(|tab| tab.session.as_ref()));
        let open: std::collections::HashSet<_> = sessions
            .iter()
            .map(|session| session.editor.doc.id.clone())
            .collect();
        self.recovery_backups
            .committed
            .retain(|id, _| open.contains(id));
        let changed: Vec<_> = sessions
            .into_iter()
            .filter(|session| {
                !session.viewing
                    && self.recovery_backups.committed.get(&session.editor.doc.id)
                        != Some(&session.editor.revision)
                    && session.dirty()
            })
            .collect();
        if changed.is_empty() {
            return;
        }
        let interval = Duration::from_secs(10);
        let elapsed = self.recovery_backups.last_attempt.elapsed();
        if self.recovery_backups.pending.is_none()
            && elapsed >= interval
            && self.ime_preedit.is_empty()
        {
            let root = {
                #[cfg(not(test))]
                {
                    Some(persistence::data_dir())
                }
                #[cfg(test)]
                {
                    self.recovery_backups.root.clone()
                }
            };
            if let Some(root) = root {
                let copies: Vec<_> = changed
                    .into_iter()
                    .map(|session| (session.editor.doc.clone(), session.editor.revision))
                    .collect();
                let captured = std::time::SystemTime::now();
                self.persist_session();
                let (tx, rx) = mpsc::channel();
                let repaint = ctx.clone();
                self.recovery_backups.pending = Some(rx);
                std::thread::spawn(move || {
                    let results = copies
                        .into_iter()
                        .map(|(doc, revision)| {
                            let result =
                                persistence::recovery::checkpoint_at(&root, &doc, captured);
                            (doc.id, revision, result)
                        })
                        .collect();
                    let _ = tx.send(results);
                    repaint.request_repaint();
                });
            }
            self.recovery_backups.last_attempt = Instant::now();
        }
        ctx.request_repaint_after(interval.saturating_sub(elapsed).max(Duration::from_secs(1)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn active_typing_and_disabled_autosave_still_back_up_all_open_documents_and_tabs() {
        let ctx = Context::default();
        fonts::install(&ctx);
        let mut app = AlphaDocs::fresh(
            &ctx,
            Preferences {
                autosave: false,
                check_updates: false,
                ..Default::default()
            },
            vec![],
        );
        app.home = false;
        for index in 0..3 {
            let mut session =
                DocumentSession::new(Document::new(&format!("Unsaved {index}")), None);
            session.editor.insert("First chapter café");
            session.editor.add_tab();
            session.editor.insert("Second chapter 😀");
            app.tabs.open(&mut app.session, session);
        }
        let root = std::env::temp_dir().join(format!(
            "alphadocs-backup-worker-{}",
            app.session.editor.doc.id
        ));
        app.recovery_backups.root = Some(root.clone());
        app.recovery_backups.last_attempt = Instant::now() - Duration::from_secs(11);
        let old = app.session.editor.doc.clone();
        app.poll_recovery_backups(&ctx);
        app.session.editor.insert(" More active typing");
        let results = app
            .recovery_backups
            .pending
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        assert!(results.iter().all(|(_, _, result)| result.is_ok()));
        assert_eq!(results.len(), 3);
        let (tx, rx) = mpsc::channel();
        tx.send(results).unwrap();
        app.recovery_backups.pending = Some(rx);
        app.poll_recovery_backups(&ctx);
        let copies = persistence::recovery::versions(&root, &old.id);
        assert_eq!(persistence::load_document(&copies[0]).unwrap(), old);
        assert_eq!(old.tabs.len(), 2);
        assert!(
            matches!(&old.tab_blocks(0)[0],Block::Paragraph(paragraph) if paragraph.text().contains("First chapter"))
        );
        assert!(old.text().contains("Second chapter"));
        assert!(!root.join("documents").exists());
        app.recovery_backups.last_attempt = Instant::now() - Duration::from_secs(11);
        app.poll_recovery_backups(&ctx);
        let results = app
            .recovery_backups
            .pending
            .take()
            .unwrap()
            .recv_timeout(Duration::from_secs(10))
            .unwrap();
        assert_eq!(results.len(), 1);
        assert!(results[0].2.is_ok());
        let newest = persistence::recovery::versions(&root, &old.id);
        assert_eq!(newest.len(), 2);
        assert_eq!(
            persistence::load_document(&newest[0]).unwrap(),
            app.session.editor.doc
        );
        assert_eq!(persistence::recovery::restore(&root).unwrap(), 3);
        std::fs::remove_dir_all(root).unwrap();
    }
}
