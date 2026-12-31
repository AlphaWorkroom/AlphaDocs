use super::*;

pub(super) fn checkbox(ui: &mut Ui, value: &mut bool, label: &str, p: Palette) -> egui::Response {
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.corner_radius = egui::CornerRadius::same(2);
            w.bg_stroke = Stroke::new(1.0, p.border);
        }
        ui.checkbox(value, label)
    })
    .inner
}

impl AlphaDocs {
    pub(super) fn preferences_dialog(&mut self, ui: &mut Ui, close: &mut bool) {
        let p = self.palette;
        ui.label(RichText::new("Preferences").size(24.0));
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tools.substitutions_tab, false, "General");
            ui.selectable_value(&mut self.tools.substitutions_tab, true, "Substitutions");
        });
        ui.separator();
        ui.add_space(10.0);
        let scroll=egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height()-260.0).clamp(240.0,560.0)).show(ui,|ui|{
            if self.tools.substitutions_tab {
                checkbox(ui,&mut self.prefs.typing.substitutions,"Automatic substitution",p);
                ui.label(RichText::new("Replaces whole tokens as you type; Undo restores the keystroke and replacement together. Paste is unchanged. Changes save when you close Preferences.").size(12.0).color(p.muted));
                let mut remove=None;
                egui::Grid::new("substitution_rows").num_columns(4).spacing([8.0,12.0]).show(ui,|ui|{
                    ui.label("");ui.label("Replace");ui.label("With");ui.label("");ui.end_row();
                    for (i,s) in self.prefs.typing.replacements.iter_mut().enumerate(){
                        ui.push_id(i,|ui|{
                            checkbox(ui,&mut s.enabled,"",p);
                            ui.add(egui::TextEdit::singleline(&mut s.from).desired_width(118.0).char_limit(128));
                            ui.add(egui::TextEdit::singleline(&mut s.to).desired_width(118.0).char_limit(512));
                            if icons::button(ui,Icon::Close,"Remove substitution",false,true).clicked(){remove=Some(i);}ui.end_row();
                        });
                    }
                });
                if let Some(i)=remove{self.prefs.typing.replacements.remove(i);}
                if ui.add_enabled(self.prefs.typing.replacements.len()<100,egui::Button::new("+ Add substitution")).clicked(){self.prefs.typing.replacements.push(crate::writing::Substitution{enabled:true,from:String::new(),to:String::new()});}
            }else{
                Frame::new().fill(p.toolbar).corner_radius(12).inner_margin(14).show(ui,|ui|{
                    ui.horizontal(|ui|{ui.label(RichText::new("Autosave").strong().size(16.0));ui.label(RichText::new(if self.prefs.autosave {"On"}else{"Off"}).color(p.accent));});
                    let r=checkbox(ui,&mut self.prefs.autosave,"Enable autosave",p);
                    #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new("autosave_preference_bounds"),r.rect));
                    #[cfg(not(test))] let _=r;
                    ui.label(RichText::new(if self.prefs.autosave {"Saves locally after 30 seconds without editing. Each edit restarts the wait, so autosave stays out of the way while you type."}else{"Autosave is off. Use Save to keep your work. Closing or switching documents still saves them locally."}).size(12.0).color(p.muted));
                });
                ui.add_space(14.0);
                Frame::new().fill(p.toolbar).corner_radius(12).inner_margin(14).show(ui,|ui|{
                    ui.label(RichText::new("Recovery backups").strong().size(16.0));
                    checkbox(ui,&mut self.prefs.recovery_backups,"Keep recovery backups while editing",p);
                    ui.label(RichText::new("Every 10 seconds, keeps a local recovery copy even while you type or autosave is off. Retains the last 30 copies per document, including unnamed documents and all tabs. Reopens newer recovery work after an interrupted session. File → Version history shows previous copies.").size(12.0).color(p.muted));
                    if !self.prefs.recovery_backups { ui.label(RichText::new("Recovery is off. Changes since your last successful save can be lost if the app or computer stops.").size(12.0).color(p.accent)); }
                });
                ui.add_space(14.0);
                Frame::new().fill(p.toolbar).corner_radius(12).inner_margin(14).show(ui,|ui|{
                    ui.label(RichText::new("Spelling and grammar").strong().size(16.0));
                    let language = &mut self.prefs.autocorrect.language;
                    let previous = *language;
                    ui.horizontal(|ui| {
                        ui.label("Language");
                        egui::ComboBox::from_id_salt("proofing_language").width(205.0)
                            .selected_text(language.label()).show_ui(ui, |ui| {
                                use crate::proofing::English::*;
                                for choice in [Australian, British, American] {
                                    ui.selectable_value(language, choice, choice.label());
                                }
                            });
                    });
                    if *language != previous {
                        self.proof_state = None;
                        self.automatic_spelling = Default::default();
                    }
                    let response=checkbox(ui,&mut self.prefs.autocorrect.enabled,"Automatically correct confident spelling errors",p);
                    #[cfg(test)] ui.ctx().data_mut(|data|data.insert_temp(Id::new("autocorrect_preference_bounds"),response.rect));
                    #[cfg(not(test))] let _=response;
                    ui.add_enabled_ui(self.prefs.autocorrect.enabled,|ui|{
                        ui.horizontal(|ui|{
                            ui.label("Minimum confidence score");
                            Frame::new().stroke(Stroke::new(1.0,p.border)).corner_radius(4).inner_margin(6).show(ui,|ui|{
                                ui.add(egui::DragValue::new(&mut self.prefs.autocorrect.minimum_score).range(90..=100).suffix(" /100").speed(1));
                            });
                        });
                        checkbox(ui,&mut self.prefs.autocorrect.learn,"Learn from accepted corrections and Undo",p);
                    });
                    ui.label(RichText::new("Space or Enter finishes a word. Corrects clear typos and capitalises a standalone “i”. The default score is 95/100. Undo teaches AlphaDocs to keep your spelling. Learning stays on this computer for each language.").size(12.0).color(p.muted));
                    ui.horizontal(|ui|{
                        ui.label(format!("{} remembered spelling choices",self.prefs.autocorrect.learned.len()));
                        if ui.add_enabled(!self.prefs.autocorrect.learned.is_empty(),egui::Button::new("Reset learning")).clicked(){self.prefs.autocorrect.learned.clear();}
                    });
                });
                ui.add_space(14.0);
                Frame::new().fill(p.toolbar).corner_radius(12).inner_margin(14).show(ui,|ui|{
                    ui.label(RichText::new("Table calculations").strong().size(16.0));
                    let r=checkbox(ui,&mut self.prefs.auto_recalculate_tables,"Automatically recalculate table formulas",p);
                    #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new("table_calculation_preference_bounds"),r.rect));
                    #[cfg(not(test))] let _=r;
                    ui.label(RichText::new("Updates results as you edit table values. Undo restores the edited value and its results together. When off, use Recalculate table from the cell menu.").size(12.0).color(p.muted));
                });
                ui.add_space(14.0);
                self.dictionary_preferences(ui);
                ui.label("Appearance");ui.horizontal(|ui|{for (t,label) in [(Theme::System,"System"),(Theme::Light,"Light"),(Theme::Dark,"Dark")] {ui.radio_value(&mut self.prefs.theme,t,label);}});
                checkbox(ui,&mut self.prefs.outline,"Show document outline",p);
                checkbox(ui,&mut self.prefs.ruler,"Show ruler",p);
                checkbox(ui,&mut self.prefs.counts,"Display word count while typing",p);
                if self.prefs.counts {checkbox(ui,&mut self.prefs.page_words,"Show current page word count beside total",p);}
                ui.add_space(14.0);ui.separator();ui.label("While typing · off until you enable them");
                checkbox(ui,&mut self.prefs.typing.capitalize,"Automatically capitalize sentence starts",p);
                checkbox(ui,&mut self.prefs.typing.smart_quotes,"Use smart quotes",p);
                checkbox(ui,&mut self.prefs.typing.detect_links,"Automatically detect http(s) and www links",p);
                checkbox(ui,&mut self.prefs.typing.detect_lists,"Automatically detect - / * / 1. lists",p);
                ui.add_enabled(false,egui::Checkbox::new(&mut false,"Enable Markdown")).on_disabled_hover_text("Markdown export is available. Full Markdown typing shortcuts are not implemented.");
                ui.add_enabled(false,egui::Checkbox::new(&mut false,"Smart Reply suggestions")).on_disabled_hover_text("AlphaDocs does not include a generative writing assistant.");
                ui.label(RichText::new("Use Insert → Emoji for the complete offline emoji picker.").size(12.0).color(p.muted));
                ui.add_space(14.0);ui.separator();
                let r=checkbox(ui,&mut self.prefs.online_translation,"Enable online document translation (MyMemory)",p);
                #[cfg(test)] ui.ctx().data_mut(|d|d.insert_temp(Id::new("translation_preference_bounds"),r.rect));
                #[cfg(not(test))] let _=r;
                ui.label(RichText::new("Opt-in: adds Tools → Translate document. Nothing is sent when you enable this. Clicking Translate sends document text to Translated's MyMemory service, subject to its terms and a free 5,000-character daily quota.").size(12.0).color(p.muted));
                ui.hyperlink_to("MyMemory terms and privacy","https://mymemory.translated.net/doc/tos.php");
                checkbox(ui,&mut self.prefs.check_updates,"Automatically check GitHub for updates daily",p);
            }
        });
        #[cfg(test)]
        ui.ctx().data_mut(|data| {
            data.insert_temp(Id::new("preferences_scroll_bounds"), scroll.inner_rect)
        });
        #[cfg(not(test))]
        let _ = scroll;
        ui.add_space(18.0);
        ui.with_layout(UiLayout::right_to_left(Align::Center), |ui| {
            if primary(ui, "Done", p, true).clicked() {
                *close = true;
            }
        });
    }
}
