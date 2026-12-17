use super::*;
use crate::grammar::{self, Change};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

pub(super) struct Review {
    source: (String, String, u64),
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Result<Vec<Change>, String>>,
    changes: Option<Vec<Change>>,
    error: Option<String>,
}

impl Drop for Review {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl AlphaDocs {
    fn grammar_source(&self) -> (String, String, u64) {
        let e = &self.session.editor;
        (
            e.doc.id.clone(),
            e.doc.tabs[e.doc.active_tab].id.clone(),
            e.revision,
        )
    }

    pub(super) fn start_grammar_review(&mut self, ctx: &Context) {
        if self.session.viewing || !self.session.editor.collaboration_writable() {
            return;
        }
        self.proof_state = None;
        let (tx, rx) = mpsc::channel();
        let doc = self.session.editor.doc.clone();
        let mut ignored = self.prefs.personal_dictionary.clone();
        ignored.extend(self.live_proof.ignored_words(&doc.id));
        let settings = self.prefs.autocorrect.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker = cancel.clone();
        let ctx = ctx.clone();
        let error = std::thread::Builder::new()
            .name("grammar review".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let result = grammar::review(&doc, &ignored, &settings, &|| {
                    worker.load(Ordering::Relaxed)
                });
                let _ = tx.send(result);
                ctx.request_repaint();
            })
            .err()
            .map(|e| e.to_string());
        self.grammar_review = Some(Review {
            source: self.grammar_source(),
            cancel,
            rx,
            changes: None,
            error,
        });
        self.dialog = Some(Dialog::Grammar);
    }

    pub(super) fn grammar_dialog(&mut self, ctx: &Context) {
        let Some(mut state) = self.grammar_review.take() else {
            self.dialog = None;
            return;
        };
        if state.source != self.grammar_source()
            || self.session.viewing
            || !self.session.editor.collaboration_writable()
        {
            state.error =
                Some("The tab or editing access changed. Run Autocorrect all again.".into());
            state.cancel.store(true, Ordering::Relaxed);
        }
        if state.changes.is_none() && state.error.is_none() {
            match state.rx.try_recv() {
                Ok(Ok(changes)) => state.changes = Some(changes),
                Ok(Err(e)) => state.error = Some(e),
                Err(mpsc::TryRecvError::Disconnected) => {
                    state.error = Some("The review stopped. No changes were made.".into())
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(200))
                }
            }
        }
        let p = self.palette;
        let mut apply = false;
        let mut close = false;
        let doc = &self.session.editor.doc;
        let modal = egui::Modal::new(Id::new("grammar_review")).frame(
            Frame::new()
                .fill(p.chrome)
                .corner_radius(24)
                .inner_margin(24),
        );
        let response = modal.show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 90.).clamp(340., 560.));
            ui.horizontal(|ui| {
                ui.label(RichText::new("Autocorrect all").size(24.));
                ui.with_layout(UiLayout::right_to_left(Align::Center), |ui| {
                    close = icons::button(ui, Icon::Close, "Close review", false, true).clicked();
                });
            });
            ui.add_space(6.);
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "{}  ·  {} only",
                        self.prefs.autocorrect.language.label(),
                        doc.tabs[doc.active_tab].title
                    ))
                    .color(p.muted),
                )
                .truncate(),
            );
            ui.add_space(16.);
            let mut selected = 0;
            let mut done = false;
            if let Some(err) = &state.error {
                ui.label(err);
                done = true;
            } else if let Some(changes) = &mut state.changes {
                if changes.is_empty() {
                    ui.label("No spelling or grammar issues found in this tab.");
                    done = true;
                } else {
                    let count = changes.len();
                    ui.label(
                        RichText::new(if count == 1 {
                            "1 issue found".into()
                        } else {
                            format!("{count} issues found")
                        })
                        .strong(),
                    );
                    ui.add_space(6.);
                    let row_height = 82.;
                    let stride = row_height + ui.spacing().item_spacing.y;
                    let rows = ((ctx.content_rect().height() - 280.) / stride)
                        .floor()
                        .clamp(1., 5.);
                    let height = rows * stride - ui.spacing().item_spacing.y;
                    egui::ScrollArea::vertical()
                        .id_salt(("grammar_results", &state.source))
                        .max_height(height)
                        .auto_shrink([false, true])
                        .show_rows(ui, row_height, count, |ui, range| {
                            for (i, change) in changes[range.clone()].iter_mut().enumerate() {
                                ui.push_id(i + range.start, |ui| {
                                    review_row(ui, doc, change, p);
                                });
                            }
                        });
                    selected = changes.iter().filter(|c| c.selected.is_some()).count();
                    ui.add_space(10.);
                    ui.label(
                        RichText::new(
                            "Review the suggestions before applying. One Undo restores the tab.",
                        )
                        .small()
                        .color(p.muted),
                    );
                }
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Checking text and table cells on this device…");
                });
            }
            ui.add_space(16.);
            ui.with_layout(UiLayout::right_to_left(Align::Center), |ui| {
                if done {
                    close |= primary(ui, "Done", p, true).clicked();
                } else {
                    let total = state.changes.as_ref().map_or(0, Vec::len);
                    let label = match selected {
                        0 => "Apply changes".into(),
                        n if n == total => format!("Apply all ({n})"),
                        n => format!("Apply {n}"),
                    };
                    apply = primary(ui, &label, p, selected > 0).clicked();
                    close |= ui.button("Cancel").clicked();
                }
            });
        });
        self.feature_destination(feature_search::Target::Dialog, response.response.rect);
        if apply && let Some(changes) = &state.changes {
            match self.session.editor.apply_grammar(changes) {
                Ok(count) => {
                    self.status = format!(
                        "Applied {count} {} in this tab",
                        if count == 1 {
                            "correction"
                        } else {
                            "corrections"
                        }
                    );
                    close = true;
                }
                Err(error) => state.error = Some(error),
            }
        }
        if close || response.should_close() {
            self.dialog = None;
            self.refocus = true;
        } else {
            self.grammar_review = Some(state)
        }
    }
}

fn review_row(ui: &mut Ui, doc: &Document, change: &mut Change, p: Palette) {
    let a = change.address;
    let location = if matches!(doc.blocks.get(a.block), Some(Block::Table(_))) {
        format!(
            "Table {} · row {}, column {}",
            a.block + 1,
            a.row + 1,
            a.cell + 1
        )
    } else {
        format!("Paragraph {}", a.block + 1)
    };
    let width = ui.available_width() - 10.;
    ui.allocate_ui_with_layout(vec2(width, 82.), UiLayout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        ui.horizontal(|ui| {
            let mut checked = change.selected.is_some();
            if ui
                .add_enabled(
                    change.choices.len() == 1 || checked,
                    egui::Checkbox::without_text(&mut checked),
                )
                .on_hover_text("Include this change")
                .changed()
            {
                change.selected = checked.then_some(0);
            }
            let from = change.original.trim();
            if change.choices.len() > 1 {
                let choice = change
                    .selected
                    .map_or("Choose a correction", |i| change.choices[i].as_str());
                ui.add_sized([width * 0.32, 24.], egui::Label::new(from).truncate());
                egui::ComboBox::from_id_salt("choice")
                    .width(width * 0.5)
                    .selected_text(choice)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut change.selected, None, "Skip this change");
                        for (j, text) in change.choices.iter().enumerate() {
                            ui.selectable_value(&mut change.selected, Some(j), text);
                        }
                    });
            } else {
                let text = match change.choices.first() {
                    Some(to) if to.is_empty() => format!("Remove “{from}”"),
                    Some(to) => format!("{from}   →   {to}"),
                    None => format!("{from}   ·   Review manually"),
                };
                ui.add(egui::Label::new(RichText::new(&text).color(p.accent).strong()).truncate())
                    .on_hover_text(text);
            }
        });
        let line = format!("{}  ·  {}", location, change.message);
        ui.add(egui::Label::new(RichText::new(&line).size(12.).color(p.muted)).truncate())
            .on_hover_text(line);
        ui.add(egui::Label::new(&change.context).truncate())
            .on_hover_text(&change.context);
        ui.separator();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_dialog_rejects_stale_tab_and_respects_viewing_mode() {
        for theme in [Theme::Light, Theme::Dark] {
            let ctx = Context::default();
            fonts::install(&ctx);
            let mut app = AlphaDocs::fresh(
                &ctx,
                Preferences {
                    theme,
                    ..Default::default()
                },
                vec![],
            );
            app.home = false;
            app.session.viewing = true;
            app.execute(Action::AutocorrectAll, &ctx);
            assert!(app.grammar_review.is_none());
            app.session.viewing = false;
            app.session
                .editor
                .insert("She are here. They is late. We was there. I has the the book.");
            let before = app.session.editor.doc.clone();
            app.execute(Action::AutocorrectAll, &ctx);
            let state = app.grammar_review.as_mut().unwrap();
            let results = state
                .rx
                .recv_timeout(Duration::from_secs(30))
                .unwrap()
                .unwrap();
            assert!(results.len() >= 5);
            state.changes = Some(results);
            app.feature_pulse = Some((Instant::now(), feature_search::Target::Dialog));
            let frame = |app: &mut AlphaDocs| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 640.))),
                        ..Default::default()
                    },
                    |ui| app.update_ui(ui),
                );
                output.textures_delta.clear();
            };
            for _ in 0..3 {
                frame(&mut app);
            }
            let rect = app.feature_rect.unwrap();
            assert!(rect.top() >= 0. && rect.bottom() <= 640., "{rect:?}");
            assert_eq!(app.session.editor.doc, before);
            app.session.editor.add_tab();
            frame(&mut app);
            assert!(
                app.grammar_review
                    .as_ref()
                    .is_none_or(|s| s.error.is_some())
            );
            assert_eq!(app.session.editor.doc.tab_blocks(0), before.tab_blocks(0));
        }
    }
}
