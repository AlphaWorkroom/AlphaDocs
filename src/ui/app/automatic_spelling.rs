use super::*;
use std::sync::mpsc::{self, Receiver};

#[derive(Clone, PartialEq, Eq)]
struct Source(String, String, u64, Position, Position);
fn source(app: &AlphaDocs) -> Source {
    let editor = &app.session.editor;
    Source(
        editor.doc.id.clone(),
        editor.doc.tabs[editor.doc.active_tab].id.clone(),
        editor.revision,
        editor.caret,
        editor.anchor,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coalesced_words_keep_the_last_request_without_spawning_parallel_workers() {
        let (ctx, mut app) = app();
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![]);
        ctx.memory_mut(|memory| memory.request_focus(Id::new("document_canvas")));
        frame(
            &ctx,
            &mut app,
            vec![
                Event::Text("native ".into()),
                Event::Text("recovery ".into()),
                Event::Text("teh ".into()),
            ],
        );
        for _ in 0..3 {
            if app.automatic_spelling.pending.is_none() {
                break;
            }
            wait_for_candidate(&mut app);
            app.poll_automatic_spelling(&ctx);
        }
        assert_eq!(app.session.editor.doc.text(), "native recovery the ");
        assert!(app.automatic_spelling.pending.is_none());
        assert!(app.automatic_spelling.waiting.is_none());
    }
    fn frame(ctx: &Context, app: &mut AlphaDocs, events: Vec<Event>) {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
                events,
                ..Default::default()
            },
            |ui| app.update_ui(ui),
        );
        output.textures_delta.clear();
    }
    #[test]
    fn contractions_survive_each_keystroke_and_enter_corrects_before_continued_typing() {
        for smart in [false, true] {
            let (ctx, mut app) = app();
            app.prefs.typing.smart_quotes = smart;
            frame(&ctx, &mut app, vec![]);
            frame(&ctx, &mut app, vec![]);
            ctx.memory_mut(|m| m.request_focus(Id::new("document_canvas")));
            for c in "couldn't ".chars() {
                frame(&ctx, &mut app, vec![Event::Text(c.to_string())]);
                assert!(
                    app.automatic_spelling.pending.is_none(),
                    "unexpected request at {c}"
                );
            }
            let enter = || Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            frame(
                &ctx,
                &mut app,
                vec![
                    Event::Text("i".into()),
                    enter(),
                    Event::Text("teh".into()),
                    enter(),
                    Event::Text("i ".into()),
                ],
            );
            let apostrophe = if smart { '’' } else { '\'' };
            assert_eq!(
                app.session.editor.doc.text(),
                format!("couldn{apostrophe}t I\nthe\nI ")
            );
            assert_eq!(app.session.editor.caret.offset, 2);
            assert_eq!(app.session.editor.caret.address.block, 2);
            app.undo_with_spelling_learning();
            assert!(app.session.editor.doc.text().ends_with("i "));
        }
    }

    #[test]
    fn real_input_frames_correct_canvas_typing_but_leave_find_text_alone() {
        let (ctx, mut app) = app();
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![]);
        ctx.memory_mut(|memory| memory.request_focus(Id::new("document_canvas")));
        frame(&ctx, &mut app, vec![Event::Text("Teh ".into())]);
        frame(&ctx, &mut app, vec![]);
        assert_eq!(app.session.editor.doc.text(), "The ");
        frame(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }],
        );
        assert_eq!(app.session.editor.doc.text(), "Teh ");
        assert!(
            app.prefs
                .autocorrect
                .learned
                .iter()
                .any(|entry| entry.blocked)
        );
        app.execute(Action::Find, &ctx);
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![]);
        let before = app.session.editor.doc.clone();
        frame(&ctx, &mut app, vec![Event::Text("teh ".into())]);
        assert_eq!(app.session.editor.doc, before);
        assert!(app.automatic_spelling.pending.is_none());
    }
    fn app() -> (Context, AlphaDocs) {
        let ctx = Context::default();
        fonts::install(&ctx);
        let mut app = AlphaDocs::fresh(&ctx, Preferences::default(), vec![]);
        app.home = false;
        (ctx, app)
    }
    fn wait_for_candidate(app: &mut AlphaDocs) {
        let mut job = app
            .automatic_spelling
            .pending
            .take()
            .expect("Completed word queued");
        let value = job
            .receiver
            .recv_timeout(Duration::from_secs(10))
            .expect("Offline dictionary responded");
        let (tx, rx) = mpsc::channel();
        tx.send(value).unwrap();
        job.receiver = rx;
        app.automatic_spelling.pending = Some(job);
    }
    #[test]
    fn typed_correction_retains_style_caret_and_undo_teaches_rejection() {
        let (ctx, mut app) = app();
        app.session.editor.typing.bold = true;
        app.session
            .editor
            .type_text("Café 😀 teh ", &app.prefs.typing);
        let original = app.session.editor.doc.clone();
        app.completed_word(&ctx);
        app.poll_automatic_spelling(&ctx);
        assert_eq!(app.session.editor.doc.text(), "Café 😀 the ");
        assert_eq!(app.session.editor.caret.offset, 11);
        assert!(
            app.session
                .editor
                .doc
                .paragraph(Address::default())
                .unwrap()
                .chars
                .iter()
                .all(|c| c.style.bold)
        );
        app.undo_with_spelling_learning();
        assert_eq!(app.session.editor.doc, original);
        assert!(
            app.prefs
                .autocorrect
                .learned
                .iter()
                .any(|entry| entry.from == "teh" && entry.blocked)
        );
        app.completed_word(&ctx);
        app.poll_automatic_spelling(&ctx);
        assert_eq!(app.session.editor.doc, original);
    }
    #[test]
    fn changed_revision_and_viewing_reject_pending_corrections_and_links_are_excluded() {
        let (ctx, mut app) = app();
        app.session.editor.insert("documment ");
        app.completed_word(&ctx);
        wait_for_candidate(&mut app);
        app.session.editor.insert("next");
        let original = app.session.editor.doc.clone();
        app.poll_automatic_spelling(&ctx);
        assert_eq!(app.session.editor.doc, original);
        app.session.editor.insert(" documment ");
        app.completed_word(&ctx);
        wait_for_candidate(&mut app);
        app.session.viewing = true;
        let original = app.session.editor.doc.clone();
        app.poll_automatic_spelling(&ctx);
        assert_eq!(app.session.editor.doc, original);
        app.session.viewing = false;
        for token in ["https://teh.com ", "user@teh.com ", "pre-teh "] {
            app.session.editor.insert(token);
            app.completed_word(&ctx);
            assert!(app.automatic_spelling.pending.is_none(), "{token}");
        }
    }
}
struct Job {
    source: Source,
    address: Address,
    start: usize,
    original: String,
    receiver: Receiver<Option<(String, u8)>>,
}
struct Applied {
    source: Source,
    address: Address,
    original: String,
    replacement: String,
    start: usize,
}
#[derive(Default)]
pub(super) struct AutomaticSpelling {
    pending: Option<Job>,
    waiting: Option<(Source, Position, bool)>,
    last: Option<Applied>,
}
impl AlphaDocs {
    /// Called only after document typing, never paste, import or background scans.
    pub(super) fn completed_word(&mut self, ctx: &Context) {
        self.completed_word_at(ctx, self.session.editor.caret, true);
    }
    pub(super) fn completed_word_at(
        &mut self,
        ctx: &Context,
        position: Position,
        needs_separator: bool,
    ) {
        if !self.prefs.autocorrect.enabled
            || self.session.viewing
            || self.home
            || self.dialog.is_some()
            || !self.ime_preedit.is_empty()
        {
            return;
        }
        let Some(p) = self.session.editor.doc.paragraph(position.address) else {
            return;
        };
        let mut end = position.offset.min(p.chars.len());
        // Apostrophes, hyphens and other punctuation can continue a word, URL or
        // identifier. Only commit after whitespace or an explicit line break.
        if end == 0 || (needs_separator && !p.chars[end - 1].ch.is_whitespace()) {
            return;
        }
        while end > 0
            && (matches!(
                p.chars[end - 1].ch,
                '.' | ',' | '!' | '?' | ';' | ')' | '"' | '”'
            ) || p.chars[end - 1].ch.is_whitespace())
        {
            end -= 1;
        }
        let mut start = end;
        while start > 0 && p.chars[start - 1].ch.is_ascii_alphabetic() {
            start -= 1;
        }
        if !(3..=32).contains(&(end - start)) && !(end == start + 1 && p.chars[start].ch == 'i') {
            return;
        }
        // A URL, email, hyphenated token, formula or explicit hyperlink is never corrected.
        if p.formula.is_some() || p.chars[start..end].iter().any(|c| c.style.link.is_some()) {
            return;
        }
        if start > 0
            && !p.chars[start - 1].ch.is_whitespace()
            && !matches!(p.chars[start - 1].ch, '(' | '[' | '"' | '“' | '‘')
        {
            return;
        }
        let mut token_start = start;
        while token_start > 0 && !p.chars[token_start - 1].ch.is_whitespace() {
            token_start -= 1;
        }
        let token: String = p.chars[token_start..position.offset.min(p.chars.len())]
            .iter()
            .map(|c| c.ch)
            .collect();
        if token
            .trim_end_matches(|c: char| {
                c.is_whitespace() || matches!(c, '.' | ',' | '!' | '?' | ';' | ')' | '"')
            })
            .contains(['/', '@', '.', '-', '_', ':', '\\'])
        {
            return;
        }
        let original: String = p.chars[start..end].iter().map(|c| c.ch).collect();
        if self
            .live_proof
            .ignored_words(&self.session.editor.doc.id)
            .any(|w| w.eq_ignore_ascii_case(&original))
        {
            return;
        }
        if let Some(decision) = crate::autocorrect::quick_candidate(
            &original,
            &self.prefs.autocorrect,
            &self.prefs.personal_dictionary,
        ) {
            if let Some((replacement, score)) = decision {
                self.apply_typed_correction(
                    ctx,
                    position.address,
                    start,
                    original,
                    replacement,
                    score,
                );
            }
            return;
        }
        // At most one dictionary request at a time. Typing never waits for it.
        if self.automatic_spelling.pending.is_some() {
            self.automatic_spelling.waiting = Some((source(self), position, needs_separator));
            return;
        }
        let settings = self.prefs.autocorrect.clone();
        let personal = self.prefs.personal_dictionary.clone();
        let (tx, rx) = mpsc::channel();
        let word = original.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::autocorrect::candidate(&word, &settings, &personal));
            repaint.request_repaint();
        });
        self.automatic_spelling.pending = Some(Job {
            source: source(self),
            address: position.address,
            start,
            original,
            receiver: rx,
        });
    }
    pub(super) fn poll_automatic_spelling(&mut self, ctx: &Context) {
        let Some(job) = self.automatic_spelling.pending.take() else {
            return;
        };
        match job.receiver.try_recv() {
            Ok(Some((replacement, score)))
                if self.prefs.autocorrect.enabled
                    && !self.session.viewing
                    && !self.home
                    && self.dialog.is_none()
                    && score >= self.prefs.autocorrect.minimum_score.clamp(90, 100)
                    && self.ime_preedit.is_empty()
                    && job.source == source(self) =>
            {
                self.apply_typed_correction(
                    ctx,
                    job.address,
                    job.start,
                    job.original,
                    replacement,
                    score,
                );
            }
            Err(mpsc::TryRecvError::Empty) => {
                self.automatic_spelling.pending = Some(job);
            }
            _ => {}
        }
        if self.automatic_spelling.pending.is_none()
            && let Some((requested, position, separator)) = self.automatic_spelling.waiting.take()
            && requested == source(self)
        {
            self.completed_word_at(ctx, position, separator);
        }
    }
    fn apply_typed_correction(
        &mut self,
        ctx: &Context,
        address: Address,
        start: usize,
        original: String,
        replacement: String,
        score: u8,
    ) {
        if self.session.editor.correct_word(
            address,
            start..start + original.chars().count(),
            &original,
            &replacement,
        ) {
            self.status = format!(
                "Corrected {} → {replacement} · score {score}/100 · Undo to keep your spelling",
                original
            );
            self.automatic_spelling.last = Some(Applied {
                source: source(self),
                address,
                original,
                replacement,
                start,
            });
            self.scroll_caret = true;
            ctx.request_repaint();
        }
    }
    pub(super) fn undo_with_spelling_learning(&mut self) {
        let previous = source(self);
        self.session.editor.undo();
        if let Some(last) = self.automatic_spelling.last.take()
            && last.source.0 == previous.0
            && last.source.1 == previous.1
            && last.source.2 == previous.2
            && self
                .session
                .editor
                .doc
                .paragraph(last.address)
                .is_some_and(|p| {
                    p.chars
                        .iter()
                        .skip(last.start)
                        .take(last.original.chars().count())
                        .map(|c| c.ch)
                        .collect::<String>()
                        == last.original
                })
        {
            self.prefs
                .autocorrect
                .remember(&last.original, &last.replacement, true);
            self.save_spelling_learning();
        }
    }
    pub(super) fn save_spelling_learning(&mut self) {
        #[cfg(not(test))]
        if let Err(error) = persistence::save_preferences(&self.prefs) {
            self.status = format!("Could not save spelling preferences: {error}");
        }
    }
}
