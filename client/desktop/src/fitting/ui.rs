//! 试衣间只占标题页，不启动世界。重读在后台进行，同一时间只允许一个候选目录。
use super::{Catalog, Motion, Room};
use crate::{storage, voxel_pack};
use egui::{vec2, TextureHandle, Ui};
mod canvas;
mod options;
use mw_ui::i18n::tr;
use std::thread::JoinHandle;

/// 复用预览贴图，编辑时另持一张小色卡，重读时继续显示上一份可用造型。
#[derive(Default)]
pub struct Window {
    room: Option<Room>,
    loading: Option<JoinHandle<Result<Catalog, String>>>,
    search: String,
    swatches: Option<TextureHandle>,
    saved: bool,
    reload_failed: bool,
    focused: bool,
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
            let root = self
                .room
                .as_ref()
                .and_then(|r| r.catalog.root.clone())
                .or_else(|| storage::directory().ok());
            self.loading = Some(std::thread::spawn(move || Catalog::read(&layers, root)));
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
        self.reload_failed = result.is_err();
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

    /// 仅在目录页应用时写偏好。编辑页取消只丢弃副本。
    pub fn show(&mut self, root: &mut Ui, save: impl FnOnce(&str) -> Result<(), String>) -> bool {
        self.poll();
        let screen = root.ctx().content_rect();
        root.painter()
            .rect_filled(screen, 0., root.visuals().panel_fill);
        let outer = screen.shrink(12.);
        let mut view = outer;
        let mut right = outer;
        if outer.width() < 500. && outer.height() > 440. {
            view.max.y = outer.top() + outer.height() * 0.4;
            right.min.y = view.bottom() + 8.;
        } else {
            let width = (outer.width() * 0.36)
                .clamp(256., 372.)
                .min(outer.width() * 0.68);
            right.min.x = outer.right() - width;
            view.max.x = right.left() - 12.;
        }
        let opts = |rect| egui::UiBuilder::new().max_rect(rect);
        let escape = root.input(|i| i.key_pressed(egui::Key::Escape))
            && !self.focused
            && !root.ctx().egui_wants_keyboard_input()
            && !egui::Popup::is_any_open(root.ctx());
        if view.width() > 1. {
            root.scope_builder(opts(view), |ui| self.canvas(ui, view));
        }
        let editing = self.room.as_ref().is_some_and(|r| r.editor.is_some());
        let mut apply = false;
        let mut cancel = false;
        let mut footer = right;
        footer.min.y = right.bottom() - 36.;
        root.scope_builder(opts(footer), |ui| {
            ui.horizontal(|ui| {
                let size = vec2(
                    (ui.available_width() - ui.spacing().item_spacing.x) / 2.,
                    34.,
                );
                cancel = ui
                    .add_sized(size, egui::Button::new(tr("desk.fitting.cancel")))
                    .clicked();
                let key = if editing {
                    "desk.fitting.save_as"
                } else {
                    "desk.fitting.apply"
                };
                ui.add_enabled_ui(
                    self.loading.is_none() && self.room.is_some() && !self.reload_failed,
                    |ui| {
                        apply = ui
                            .add_sized(size, egui::Button::new(tr(key)).selected(true))
                            .clicked();
                    },
                );
            });
        });
        let mut panel = right;
        panel.max.y = footer.top() - 8.;
        if let Some(editor) = self.room.as_mut().and_then(|r| r.editor.as_mut()) {
            let mut name = panel;
            name.min.y = name.bottom() - 28.;
            root.scope_builder(opts(name), |ui| {
                ui.add_sized(
                    name.size(),
                    egui::TextEdit::singleline(&mut editor.name)
                        .id_salt("copy-name")
                        .hint_text(tr("desk.fitting.name"))
                        .char_limit(64),
                );
            });
            panel.max.y = name.top() - 6.;
            if let Some(error) = &editor.error {
                let mut note = panel;
                note.min.y = note.bottom() - 38.;
                root.scope_builder(opts(note), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("error")
                        .show(ui, |ui| {
                            ui.colored_label(ui.visuals().error_fg_color, error);
                        });
                });
                panel.max.y = note.top() - 4.;
            }
        }
        root.scope_builder(opts(panel), |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("fitting", editing))
                .auto_shrink([false, false])
                .show(ui, |ui| self.options(ui));
        });
        // 输入系统在帧开始时处理 Esc，文字框此时可能已失焦。
        self.focused =
            root.ctx().egui_wants_keyboard_input() || egui::Popup::is_any_open(root.ctx());
        if cancel || escape {
            if editing {
                self.room.as_mut().unwrap().editor = None;
                self.swatches = None;
                self.painted = None;
                return false;
            }
            return true;
        }
        if apply {
            if let Some(room) = &mut self.room {
                if editing {
                    match room.save_copy() {
                        Ok(()) => {
                            self.swatches = None;
                            self.search.clear();
                            self.saved = true;
                            self.painted = None;
                        }
                        Err(e) => room.editor.as_mut().unwrap().error = Some(e),
                    }
                } else {
                    match room.apply(save) {
                        Ok(()) => return true,
                        Err(e) => self.problem = Some(e),
                    }
                }
            }
        }
        false
    }
}
