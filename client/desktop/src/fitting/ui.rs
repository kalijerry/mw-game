//! 试衣间只占标题页，不启动世界。重读在后台进行，同一时间只允许一个候选目录。
use super::{Catalog, Motion, Room};
use crate::{storage, voxel_pack};
use egui::{vec2, Align2, Color32, FontId, Rect, TextureHandle, TextureOptions, Ui};
use mw_ui::i18n::tr;
use std::thread::JoinHandle;

/// 打开后仅保留一张贴图，重读时继续显示上一份可用造型。
#[derive(Default)]
pub struct Window {
    room: Option<Room>,
    loading: Option<JoinHandle<Result<Catalog, String>>>,
    search: String,
    motion: Motion,
    problem: Option<String>,
    image: Option<TextureHandle>,
    painted: Option<f64>,
}

impl Window {
    pub(crate) fn enter() -> Self {
        let mut window = Self::default();
        window.load();
        window
    }

    /// 使用已经读好的预览内容打开界面。
    pub fn ready(room: Room, motion: Motion) -> Self {
        Self {
            room: Some(room),
            motion,
            ..Self::default()
        }
    }

    fn load(&mut self) {
        if self.loading.is_none() {
            let layers = voxel_pack::stack_dirs();
            self.loading = Some(std::thread::spawn(move || Catalog::read(&layers)));
        }
    }

    fn poll(&mut self) {
        if !self.loading.as_ref().is_some_and(JoinHandle::is_finished) {
            return;
        }
        let result = self
            .loading
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err(tr("desk.fitting.load_error")));
        match result {
            Ok(catalog) => {
                if let Some(room) = &mut self.room {
                    room.replace(catalog);
                } else {
                    let id = std::env::var("MW_FIGURE")
                        .ok()
                        .or_else(storage::load_outfit);
                    self.room = Some(Room::with_catalog(catalog, id.as_deref().unwrap_or("")));
                }
                self.problem = None;
                self.painted = None;
            }
            Err(e) => self.problem = Some(e),
        }
    }

    /// 绘制一帧。仅点击应用时调用保存函数，返回真表示可以关闭。
    pub fn show(&mut self, root: &mut Ui, save: impl FnOnce(&str) -> Result<(), String>) -> bool {
        self.poll();
        let screen = root.ctx().content_rect();
        let bg = root.painter();
        bg.rect_filled(screen, 0., root.visuals().panel_fill);
        let outer = screen.shrink(12.);
        let split = outer.right() - (outer.width() * 0.36).clamp(218., 372.);
        let view = Rect::from_min_max(outer.min, egui::pos2(split - 12., outer.bottom()));
        let right = Rect::from_min_max(egui::pos2(split, outer.top()), outer.max);
        let opts = |rect| egui::UiBuilder::new().max_rect(rect);
        if view.width() > 1. {
            root.scope_builder(opts(view), |ui| self.canvas(ui, view));
        }
        let close = root.input(|i| i.key_pressed(egui::Key::Escape));
        let mut apply = false;
        let mut cancel = false;
        let footer = Rect::from_min_size(
            right.left_bottom() - vec2(0., 36.),
            vec2(right.width(), 36.),
        );
        root.scope_builder(opts(footer), |ui| {
            ui.horizontal(|ui| {
                let size = vec2(
                    (ui.available_width() - ui.spacing().item_spacing.x) / 2.,
                    34.,
                );
                cancel = ui
                    .add_sized(size, egui::Button::new(tr("desk.fitting.cancel")))
                    .clicked();
                ui.add_enabled_ui(
                    self.loading.is_none() && self.problem.is_none() && self.room.is_some(),
                    |ui| {
                        apply = ui
                            .add_sized(
                                size,
                                egui::Button::new(tr("desk.fitting.apply")).selected(true),
                            )
                            .clicked();
                    },
                );
            });
        });
        let panel = Rect::from_min_max(right.min, right.right_bottom() - vec2(0., 46.));
        root.scope_builder(opts(panel), |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| self.options(ui));
        });
        if cancel || close {
            return true;
        }
        if apply {
            if let Some(room) = &self.room {
                match room.apply(save) {
                    Ok(()) => return true,
                    Err(e) => self.problem = Some(e),
                }
            }
        }
        false
    }

    fn options(&mut self, ui: &mut Ui) {
        ui.heading(tr("ui.title.fitting"));
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui| {
            if self.loading.is_some() {
                ui.spinner();
                ui.label(tr("desk.fitting.loading"));
            } else if ui.button(tr("desk.fitting.reload")).clicked() {
                self.load();
            }
        });
        if let Some(err) = &self.problem {
            ui.colored_label(ui.visuals().error_fg_color, err);
            if self.room.is_some() {
                ui.label(tr("desk.fitting.retained"));
            }
        }
        let Some(room) = &mut self.room else { return };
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
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .desired_width(f32::INFINITY)
                .char_limit(48)
                .hint_text(tr("desk.fitting.search")),
        );
        ui.add_space(4.);
        let mut choice = None;
        let mut found = false;
        for id in room.ids(&self.search) {
            found = true;
            let label = room.catalog.book.outfit(id).map_or_else(
                || tr(&format!("desk.outfit.{id}")),
                |look| look.name.clone(),
            );
            let line = format!("{label}\n{id}");
            let b = egui::Button::selectable(id == room.selected(), line);
            if ui.add_sized([ui.available_width(), 42.], b).clicked() {
                choice = Some(id.to_owned());
            }
        }
        if !found {
            ui.label(tr("desk.fitting.no_matches"));
        }
        if let Some(id) = choice {
            room.select(&id);
            self.painted = None;
        }
    }

    fn canvas(&mut self, ui: &mut Ui, rect: Rect) {
        let response = ui.allocate_rect(rect, egui::Sense::drag());
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 8., Color32::from_rgb(26, 37, 47));
        let Some(room) = &mut self.room else { return };
        let mut yaw = room.yaw;
        let mut zoom = room.zoom;
        if response.dragged() {
            yaw += response.drag_delta().x * 0.013;
        }
        if response.hovered() {
            zoom *= ui.input(|i| (0.002 * i.smooth_scroll_delta.y).exp());
        }
        room.camera(yaw, zoom);
        let now = ui.input(|i| i.time);
        let elapsed = self.painted.map_or(0., |last| now - last);
        if self.painted.is_none() || elapsed >= 1. / 30. {
            let pixels = room.picture(self.motion, elapsed as f32);
            if let Some(image) = &mut self.image {
                image.set_partial([0, 0], pixels, TextureOptions::NEAREST);
            } else {
                self.image = Some(ui.ctx().load_texture(
                    "fitting",
                    pixels,
                    TextureOptions::NEAREST,
                ));
            }
            self.painted = Some(now);
        }
        let h = (rect.height() - 48.).min(rect.width() * 1.25).max(1.);
        let target = Rect::from_center_size(rect.center(), vec2(0.8 * h, h));
        if let Some(image) = &self.image {
            painter.image(
                image.id(),
                target,
                Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        painter.text(
            rect.center_top() + vec2(0., 8.),
            Align2::CENTER_TOP,
            room.selected(),
            FontId::monospace(14.),
            Color32::from_rgb(180, 225, 216),
        );
        painter.text(
            rect.center_bottom() - vec2(0., 8.),
            Align2::CENTER_BOTTOM,
            tr("desk.fitting.hint"),
            FontId::proportional(13.),
            Color32::from_gray(211),
        );
    }
}
