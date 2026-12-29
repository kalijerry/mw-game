//! 目录和编辑器共用动作与机位。编辑时锁住选款和重读。
use super::super::controls;
use super::{Motion, Window};
use egui::Ui;
use mw_ui::i18n::tr;

impl Window {
    pub(super) fn options(&mut self, ui: &mut Ui) {
        let editing = self.room.as_ref().is_some_and(|r| r.editor.is_some());
        if !editing {
            ui.heading(tr("ui.title.fitting"));
            ui.horizontal_wrapped(|ui| {
                if self.loading.is_some() {
                    ui.spinner();
                    ui.label(tr("desk.fitting.loading"));
                } else if ui.button(tr("desk.fitting.reload")).clicked() {
                    self.load();
                    self.saved = false;
                }
            });
            if let Some(err) = &self.problem {
                ui.colored_label(ui.visuals().error_fg_color, err);
                if self.reload_failed && self.room.is_some() {
                    ui.label(tr("desk.fitting.retained"));
                }
            }
        }
        let Some(room) = &mut self.room else { return };
        if !editing {
            if let Some(root) = &room.catalog.root {
                let pack_dir = root.join(super::super::model_pack::DIR_NAME);
                ui.small(mw_ui::i18n::tr_args(
                    "desk.model_pack.dir",
                    &[("path", &pack_dir.display().to_string())],
                ));
            }
            for warning in &room.catalog.warnings {
                ui.colored_label(ui.visuals().warn_fg_color, warning);
            }
            if self.saved {
                ui.strong(tr("desk.fitting.saved"));
            }
            ui.add_enabled_ui(self.loading.is_none() && !self.reload_failed, |ui| {
                if ui
                    .add_sized(
                        [ui.available_width(), 30.],
                        egui::Button::new(tr("desk.fitting.edit")),
                    )
                    .clicked()
                {
                    match room.edit() {
                        Ok(()) => {
                            self.problem = None;
                            self.saved = false;
                            self.painted = None;
                        }
                        Err(e) => self.problem = Some(e),
                    }
                }
            });
        } else {
            ui.label(tr("desk.fitting.copy"));
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (mode, key) in [
                (Motion::Idle, "desk.fitting.idle"),
                (Motion::Run, "desk.fitting.run"),
                (Motion::Jump, "desk.fitting.jump"),
            ] {
                ui.selectable_value(&mut self.motion, mode, tr(key));
            }
        });
        ui.add(
            egui::Slider::new(&mut room.yaw, 0.0..=std::f32::consts::TAU)
                .show_value(false)
                .text(tr("desk.fitting.turn")),
        );
        ui.add(
            egui::Slider::new(&mut room.zoom, 0.45..=2.)
                .show_value(false)
                .text(tr("desk.fitting.zoom")),
        );
        ui.separator();
        if let Some(editor) = &mut room.editor {
            let atlas = self
                .swatches
                .get_or_insert_with(|| controls::palette(ui, &room.catalog, editor));
            controls::draw(ui, editor, atlas);
            return;
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .desired_width(f32::INFINITY)
                .char_limit(48)
                .hint_text(tr("desk.fitting.find")),
        );
        ui.add_space(4.);
        let query = self.search.trim().to_ascii_lowercase();
        let mut choice = None;
        let mut found = false;
        for id in room.ids("") {
            let label = room.catalog.book.outfit(id).map_or_else(
                || tr(&format!("desk.outfit.{id}")),
                |look| look.name.clone(),
            );
            let author = room.catalog.packs.get(id).map(|p| p.author.as_str());
            if !query.is_empty()
                && !id.contains(&query)
                && !label.to_ascii_lowercase().contains(&query)
                && !author.is_some_and(|a| a.to_ascii_lowercase().contains(&query))
            {
                continue;
            }
            found = true;
            let line = match author {
                Some(a) => {
                    let who = mw_ui::i18n::tr_args("desk.model_pack.author", &[("author", a)]);
                    format!("{label}  ·  {who}  ·  {id}")
                }
                None => format!("{label}  ·  {id}"),
            };
            let b = egui::Button::selectable(id == room.selected(), &line).truncate();
            if ui
                .add_sized([ui.available_width(), 36.], b)
                .on_hover_text(line)
                .clicked()
            {
                choice = Some(id.to_owned());
            }
        }
        if !found {
            ui.label(tr("desk.fitting.empty"));
        }
        if let Some(id) = choice {
            room.select(&id);
            self.saved = false;
            self.painted = None;
        }
    }
}
