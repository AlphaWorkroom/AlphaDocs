use super::*;

const RECENT_LIMIT: usize = 5;

fn remember(recent: &mut Vec<String>, family: &str) {
    recent.retain(|name| !name.eq_ignore_ascii_case(family));
    recent.insert(0, family.to_owned());
    recent.truncate(RECENT_LIMIT);
}

impl AlphaDocs {
    pub(super) fn font_picker(&mut self, ui: &mut Ui, id: &str, current: &str) -> Option<String> {
        let mut chosen = None;
        let search_id = ui.make_persistent_id(("font_search", id));
        let popup = egui::ComboBox::from_id_salt(id)
            .selected_text(current)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(125.0)
            .height(360.0)
            .show_ui(ui, |ui| {
                ui.set_min_width(228.0);
                let mut query = ui.ctx().data_mut(|d| d.get_temp::<String>(search_id));
                let first = query.is_none();
                let search = ui.add(
                    egui::TextEdit::singleline(query.get_or_insert_default())
                        .hint_text("Search installed fonts")
                        .desired_width(220.0),
                );
                if first {
                    search.scroll_to_me_animation(
                        Some(Align::Min),
                        egui::style::ScrollAnimation::none(),
                    );
                }
                let query = query.unwrap_or_default();
                let filter = query.trim().to_lowercase();
                ui.ctx().data_mut(|d| d.insert_temp(search_id, query));
                ui.separator();
                let matches =
                    |name: &str| filter.is_empty() || name.to_lowercase().contains(&filter);
                let recent: Vec<_> = self
                    .prefs
                    .recent_fonts
                    .iter()
                    .take(RECENT_LIMIT)
                    .filter(|name| matches(name) && fonts::available(name))
                    .collect();
                let mut row = |ui: &mut Ui, name: &str| {
                    let response = ui.selectable_label(name == current, name);
                    #[cfg(test)]
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(Id::new(("font_row", name)), response.rect));
                    if response.clicked() {
                        chosen = Some(name.to_owned());
                        ui.close();
                    }
                };
                if !recent.is_empty() {
                    ui.label(
                        RichText::new("Recently used")
                            .size(12.0)
                            .color(self.palette.muted),
                    );
                    for name in &recent {
                        row(ui, name);
                    }
                }
                let mut others = fonts::families()
                    .iter()
                    .filter(|name| matches(name) && !recent.contains(name))
                    .peekable();
                if others.peek().is_some() {
                    if !recent.is_empty() {
                        ui.separator();
                        ui.label(
                            RichText::new("Other fonts")
                                .size(12.0)
                                .color(self.palette.muted),
                        );
                    }
                    for name in others {
                        row(ui, name);
                    }
                } else if recent.is_empty() {
                    ui.label("No matching fonts");
                }
            });
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new(("font_picker", id)), popup.response.rect));
        if popup.inner.is_none() || chosen.is_some() {
            ui.ctx().data_mut(|d| d.remove::<String>(search_id));
        }
        if let Some(name) = &chosen {
            remember(&mut self.prefs.recent_fonts, name);
            #[cfg(not(test))]
            if let Err(error) = persistence::save_preferences(&self.prefs) {
                self.status = format!("Could not save recent fonts ({error})");
            }
            self.refocus = self.dialog.is_none();
        }
        chosen
    }
}
