use super::*;
#[derive(Default)]
pub(super) struct Lookup {
    pub(super) results: Option<Box<lexicon::Results>>,
    pub(super) pending: bool,
    query: lexicon::Query,
    target: Option<Target>,
    download: Option<Receiver<Result<(), String>>>,
    message: String,
}
struct Target {
    source: (String, String, u64),
    start: Position,
    end: Position,
    word: String,
}
impl AlphaDocs {
    pub(super) fn start_lookup(&mut self) {
        let editor = &self.session.editor;
        let (mut start, mut end) = editor.range();
        let lookup = &mut self.tools.lookup;
        lookup.target = None;
        lookup.pending = false;
        if start.address != end.address
            || editor.table_selection().is_some()
            || end.offset - start.offset > 100
        {
            return;
        }
        let selected = editor.selected_text();
        let word = selected.trim();
        if word.is_empty() {
            return;
        }
        start.offset += selected.chars().take_while(|c| c.is_whitespace()).count();
        end.offset = start.offset + word.chars().count();
        lookup.query = lexicon::Query {
            text: word.into(),
            ..Default::default()
        };
        lookup.results = None;
        lookup.pending = true;
        self.tools.lookup.target = Some(Target {
            source: self.tool_source(),
            start,
            end,
            word: word.into(),
        });
    }
    pub(super) fn search_offline(&mut self, ctx: &Context) {
        let q = self.tools.lookup.query.clone();
        self.tools.lookup.pending = false;
        self.tools.lookup.results = None;
        self.tools.definition.clear();
        self.tool_job(ctx, move || {
            lexicon::search(q).map(|r| Output::Local(Box::new(r)))
        });
    }
    fn substitute(&mut self, word: &str) -> bool {
        let Some(t) = &self.tools.lookup.target else {
            return false;
        };
        if self.session.viewing || self.tool_source() != t.source {
            return false;
        }
        let editor = &mut self.session.editor;
        let (a, b) = editor.range();
        if a.address != t.start.address
            || b.address != a.address
            || a > t.start
            || b < t.end
            || editor.selected_text().trim() != t.word
        {
            return false;
        }
        let Some(p) = editor.doc.paragraph(a.address) else {
            return false;
        };
        if p.formula.is_some()
            || a.address.block == usize::MAX
            || p.snap(t.start.offset) != t.start.offset
            || p.snap(t.end.offset) != t.end.offset
        {
            return false;
        }
        let old = &p.chars[t.start.offset..t.end.offset];
        let mut replacement = word.to_owned();
        if t.word.chars().all(char::is_uppercase) {
            replacement = word.to_uppercase()
        } else if t.word.starts_with(char::is_uppercase)
            && let Some(first) = word.chars().next()
        {
            replacement.replace_range(..first.len_utf8(), &first.to_uppercase().to_string())
        }
        let n = replacement.chars().count();
        if n == 0 {
            return false;
        }
        let chars = replacement
            .chars()
            .enumerate()
            .map(|(i, ch)| StyledChar {
                ch,
                style: old[i * old.len() / n].style.clone(),
            })
            .collect();
        let before = editor.revision;
        editor.transaction(|e| {
            let p = e.doc.paragraph_mut(a.address).unwrap();
            p.replace_text(t.start.offset..t.end.offset, chars);
            e.caret = Position {
                address: a.address,
                offset: t.start.offset + n,
            };
            e.anchor = e.caret;
            e.sync_style();
        });
        if before == editor.revision {
            return false;
        }
        self.tools.lookup.target = None;
        self.refocus = true;
        self.scroll_caret = true;
        true
    }
    pub(super) fn lookup_panel(&mut self, ui: &mut Ui) {
        let busy = self.tools.job.is_some();
        let mut search = false;
        let mut online = false;
        let lookup = &mut self.tools.lookup;
        ui.label(
            RichText::new("English · Offline")
                .color(self.palette.muted)
                .size(12.),
        );
        let q = &mut lookup.query;
        ui.add_enabled_ui(!busy, |ui| {
            let r = ui.add(
                egui::TextEdit::singleline(&mut q.text)
                    .hint_text("Word or description")
                    .char_limit(120)
                    .desired_width(265.),
            );
            search = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            egui::ComboBox::from_id_salt("search_kind")
                .width(264.)
                .show_index(ui, &mut q.mode, lexicon::MODES.len(), |i| lexicon::MODES[i]);
            if q.mode == 2 {
                ui.label(
                    "Try s*e or ???? . Use @ for vowels, # for consonants and *:rain for meaning.",
                );
            }
            if q.mode == 1 {
                ui.label("Describe a word, e.g. smell of rain.");
            }
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("class")
                    .width(126.)
                    .show_index(ui, &mut q.pos, lexicon::POS.len(), |i| lexicon::POS[i]);
                search |= tonal(ui, "Search", self.palette, true).clicked();
            });
            if q.mode != 0 {
                ui.horizontal(|ui| {
                    ui.label("Letters");
                    ui.add(egui::DragValue::new(&mut q.length).range(0..=60));
                    ui.label("0 = any");
                });
                ui.checkbox(&mut q.common, "Prefer frequent words");
            }
            if q.mode == 0 {
                ui.collapsing("Online lookup", |ui| {
                    ui.small("Sends this word to Free Dictionary API or Wiktionary.");
                    online = ui.button("Search online").clicked();
                });
            }
        });
        if search && !busy {
            self.search_offline(ui.ctx());
            return;
        }
        if online {
            let word = q.text.clone();
            lookup.results = None;
            self.tools.definition.clear();
            self.tool_job(ui.ctx(), move || {
                writing::dictionary(&word).map(Output::Definition)
            });
            return;
        }
        ui.separator();
        ui.label(&self.tools.definition);
        let mut chosen = None;
        if let Some(results) = &lookup.results {
            if let Some(t) = &lookup.target
                && !self.session.viewing
            {
                ui.label(format!("Select a result to replace “{}”", t.word));
            }
            if !results.sound.is_empty() {
                ui.small(&results.sound);
            }
            for (title, list) in [
                ("Synonyms", &results.synonyms),
                ("Antonyms", &results.opposites),
                ("Related words and matches", &results.related),
            ] {
                if list.is_empty() {
                    continue;
                }
                ui.label(RichText::new(title).strong());
                ui.horizontal_wrapped(|ui| {
                    for word in list {
                        if ui.link(word).clicked() {
                            chosen = Some(word.clone())
                        }
                    }
                });
            }
            for s in &results.meanings {
                ui.add_space(6.);
                ui.label(s);
            }
            if !results.history.is_empty() {
                ui.collapsing("Webster’s · historical definitions and origins", |ui| {
                    ui.label(&results.history);
                });
            }
            if results.meanings.is_empty()
                && results.related.is_empty()
                && results.history.is_empty()
            {
                ui.label("No matching entries. Try a base form or another search mode.");
            }
        }
        ui.collapsing("Sources and licences",|ui|{ui.small("WordNet 3.0 · frequency counts from tagged senses. CMUdict · US pronunciation in ARPAbet. Results include AlphaDocs additions.");ui.small(lexicon::NOTICE);});
        if let Some(word) = chosen {
            if self.tools.lookup.target.is_some() && !self.session.viewing {
                if !self.substitute(&word) {
                    self.tools.error =
                        "Selection changed or protected. Select the word again.".into();
                }
            } else {
                self.tools.lookup.query = lexicon::Query {
                    text: word,
                    ..Default::default()
                };
                self.search_offline(ui.ctx());
            }
        }
    }
    pub(super) fn poll_download(&mut self, ctx: &Context) {
        let lookup = &mut self.tools.lookup;
        if let Some(rx) = &lookup.download {
            lookup.message = match rx.try_recv() {
                Ok(Ok(())) => "Installed. Search again to see historical entries.".into(),
                Ok(Err(e)) => e,
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(400));
                    return;
                }
                Err(_) => "Download interrupted. Try again.".into(),
            };
            lookup.download = None;
        }
    }
    pub(in crate::ui::app) fn dictionary_preferences(&mut self, ui: &mut Ui) {
        let lookup = &mut self.tools.lookup;
        ui.separator();
        ui.label(RichText::new("Extended dictionary").strong());
        ui.small("Optional historical definitions and etymologies from Webster’s Unabridged Dictionary. One download from Project Gutenberg, then offline.");
        if lookup.download.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Downloading dictionary…");
            });
        } else if lexicon::path().is_file() {
            if ui.button("Remove extended dictionary").clicked() {
                lookup.message = std::fs::remove_file(lexicon::path()).err().map_or_else(
                    || "Removed. Standard dictionary remains available.".into(),
                    |e| e.to_string(),
                );
                lookup.results = None;
            }
        } else if ui.button("Download extended dictionary · 29 MB").clicked() {
            lookup.message.clear();
            let (tx, rx) = mpsc::channel();
            lookup.download = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(lexicon::download());
            });
        }
        ui.label(&lookup.message);
        ui.separator();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synonym_replacement_preserves_style_and_undo() {
        let ctx = Context::default();
        let mut app = AlphaDocs::fresh(&ctx, Preferences::default(), vec![]);
        let e = &mut app.session.editor;
        e.insert("Happy");
        e.select_all();
        e.format(|s| {
            s.bold = true;
            s.italic = true;
        });
        let old = e.doc.clone();
        app.start_lookup();
        assert!(app.substitute("joyful"));
        let p = app
            .session
            .editor
            .doc
            .paragraph(Address::default())
            .unwrap();
        assert_eq!(p.text(), "Joyful");
        assert!(p.chars.iter().all(|c| c.style.bold && c.style.italic));
        app.session.editor.undo();
        assert_eq!(app.session.editor.doc, old);
        app.start_lookup();
        app.session.editor.place(Position::default(), false);
        assert!(!app.substitute("sad"));
    }
}
