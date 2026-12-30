//! 仪式化死亡与重生界面（E4 模态卡片）：全屏绯红暗角压暗、死因与等宽死亡坐标、
//! 可点击且支持键盘/手柄焦点的「立即重生」与「返回标题」按钮。

use super::theme_bridge::{
    modal_button_skin, mono_font, paint_modal_card_skin, semibold_font, HudPalette,
};
use super::Overlay;
use egui::epaint::{Vertex, WHITE_UV};
use egui::{Align2, Area, Color32, FontId, Id, Mesh, Order, Pos2, Rect, Shape, TextureId};
use mw_ui::i18n::{tr, tr_args};

/// 死亡界面按钮产生的动作，由窗口循环每帧取走执行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathAction {
    /// 立即重生（兼容单机与联机）。
    Respawn,
    /// 极限硬核死亡后转入旁观模式回顾世界。
    Spectate,
    /// 存档并返回标题界面。
    ReturnToTitle,
}

/// 死亡界面与四模式/极限/旁观 HUD 共享状态（从 `Overlay` 聚合以控制字段数）。
pub(super) struct DeathUi {
    pub action: std::cell::RefCell<Option<DeathAction>>,
    pub focus: std::cell::Cell<DeathFocus>,
    pub mode: std::cell::Cell<crate::survival::Mode>,
    pub hardcore: std::cell::Cell<bool>,
    pub spectator_speed_pct: std::cell::Cell<u32>,
    pub spectate_name: std::cell::RefCell<Option<String>>,
}

impl Default for DeathUi {
    fn default() -> Self {
        Self {
            action: std::cell::RefCell::new(None),
            focus: std::cell::Cell::new(DeathFocus::Respawn),
            mode: std::cell::Cell::new(crate::survival::Mode::Survival),
            hardcore: std::cell::Cell::new(false),
            spectator_speed_pct: std::cell::Cell::new(100),
            spectate_name: std::cell::RefCell::new(None),
        }
    }
}

/// 死亡界面按钮焦点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeathFocus {
    /// 主操作：「立即重生」。
    #[default]
    Respawn,
    /// 次操作：「返回标题」。
    ReturnToTitle,
}

/// 构建全屏绯红径向渐暗网格（纯 `egui::Mesh`，零着色器）。
fn death_vignette_mesh(screen: Rect) -> Option<Mesh> {
    if screen.width() <= 0.0 || screen.height() <= 0.0 {
        return None;
    }
    let edge = Color32::from_rgba_unmultiplied(116, 12, 16, 204);
    let inner = Color32::from_rgba_unmultiplied(46, 8, 12, 128);
    let dx = screen.width() * 0.24;
    let dy = screen.height() * 0.24;
    let (l, r, t, b) = (screen.left(), screen.right(), screen.top(), screen.bottom());
    let (il, ir, it, ib) = (l + dx, r - dx, t + dy, b - dy);
    let vert = |x: f32, y: f32, color: Color32| Vertex {
        pos: Pos2::new(x, y),
        uv: WHITE_UV,
        color,
    };
    let mut mesh = Mesh::with_texture(TextureId::default());
    mesh.vertices.extend_from_slice(&[
        vert(l, t, edge),
        vert(r, t, edge),
        vert(r, b, edge),
        vert(l, b, edge),
        vert(il, it, inner),
        vert(ir, it, inner),
        vert(ir, ib, inner),
        vert(il, ib, inner),
    ]);
    mesh.indices.extend_from_slice(&[
        0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7, 4, 5, 6, 4, 6, 7,
    ]);
    Some(mesh)
}

/// 死亡提示的结构化标志（替代绘制路径里的散落字符串判断）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DeathHintFlags {
    /// 是否提示遗物箱已生成。
    pub has_relic: bool,
}

/// 从死亡原因文本解析结构化提示标志，保留对既有中文/英文文本的兼容行为。
pub(super) fn parse_death_hints(cause: &str) -> DeathHintFlags {
    let has_relic = cause.contains("遗物") || cause.to_ascii_lowercase().contains("relic");
    DeathHintFlags { has_relic }
}

/// 生成死亡界面的重生点提示文案，避免误导玩家。
pub(super) fn death_respawn_hint(has_bed: Option<bool>) -> &'static str {
    match has_bed {
        Some(true) => "将在已绑定的床铺处重生",
        Some(false) => "将在世界出生点重生（床铺未绑定或已失效）",
        None => "将在已绑定的床铺或世界出生点重生",
    }
}

impl Overlay {
    /// 同步四模式、极限硬核与旁观 HUD 状态。
    pub fn sync_mode_hud(
        &self,
        mode: crate::survival::Mode,
        hardcore: bool,
        speed_pct: u32,
        spectate_name: Option<String>,
    ) {
        self.death_ui.mode.set(mode);
        self.death_ui.hardcore.set(hardcore);
        self.death_ui.spectator_speed_pct.set(speed_pct);
        *self.death_ui.spectate_name.borrow_mut() = spectate_name;
    }

    /// 取走死亡界面按钮产生的动作。
    pub fn take_death_action(&mut self) -> Option<DeathAction> {
        self.death_ui.action.borrow_mut().take()
    }

    /// 切换死亡界面按钮焦点（键盘 `Left`/`Right`/`Tab` 与手柄左右方向键共用）。
    pub fn toggle_death_focus(&self) {
        let next = match self.death_ui.focus.get() {
            DeathFocus::Respawn => DeathFocus::ReturnToTitle,
            DeathFocus::ReturnToTitle => DeathFocus::Respawn,
        };
        self.death_ui.focus.set(next);
    }

    /// 触发当前聚焦的死亡界面按钮（键盘 `Enter`/`Space` 与手柄确认键共用）。
    pub fn confirm_death_focus(&self) -> DeathAction {
        match self.death_ui.focus.get() {
            DeathFocus::Respawn if self.death_ui.hardcore.get() => DeathAction::Spectate,
            DeathFocus::Respawn => DeathAction::Respawn,
            DeathFocus::ReturnToTitle => DeathAction::ReturnToTitle,
        }
    }

    /// 绘制 E4 死亡与重生/极限旁观界面。
    pub(super) fn draw_death(
        &self,
        ctx: &egui::Context,
        screen: Rect,
        pal: &HudPalette,
        skin: Option<&mw_uipaint::GuiSkin>,
        pos: glam::DVec3,
        hardcore: bool,
    ) {
        self.death_ui.hardcore.set(hardcore);
        let bg_layer = egui::LayerId::new(Order::Foreground, Id::new("mw-death-veil"));
        let bp = ctx.layer_painter(bg_layer);
        if let Some(mesh) = death_vignette_mesh(screen) {
            bp.add(Shape::mesh(mesh));
        }
        let card_w = (screen.width() - 32.0).clamp(240.0, 380.0);
        let card_h = 224.0_f32.min((screen.height() - 24.0).max(180.0));
        let card = Rect::from_center_size(screen.center(), egui::vec2(card_w, card_h));
        let focused = self.death_ui.focus.get();

        Area::new(Id::new("mw-death-modal"))
            .order(Order::Foreground)
            .fixed_pos(card.min)
            .show(ctx, |ui| {
                ui.set_min_size(card.size());
                let p = ui.painter();
                paint_modal_card_skin(p, card, pal, skin, pal.danger);

                p.text(
                    Pos2::new(card.center().x, card.top() + 36.0),
                    Align2::CENTER_CENTER,
                    tr("desk.vitals.dead"),
                    semibold_font(p.ctx(), 28.0),
                    pal.danger,
                );
                let cause = self.death_cause.as_deref().unwrap_or("");
                if !cause.is_empty() {
                    p.text(
                        Pos2::new(card.center().x, card.top() + 72.0),
                        Align2::CENTER_CENTER,
                        cause,
                        FontId::proportional(14.5),
                        pal.text_primary,
                    );
                }
                let coords = tr_args(
                    "desk.vitals.death_pos",
                    &[
                        (
                            "x",
                            &mw_ui::privacy::mask_text(self.privacy, format!("{:.0}", pos.x)),
                        ),
                        (
                            "y",
                            &mw_ui::privacy::mask_text(self.privacy, format!("{:.0}", pos.y)),
                        ),
                        (
                            "z",
                            &mw_ui::privacy::mask_text(self.privacy, format!("{:.0}", pos.z)),
                        ),
                    ],
                );
                p.text(
                    Pos2::new(card.center().x, card.top() + 98.0),
                    Align2::CENTER_CENTER,
                    coords,
                    mono_font(12.5),
                    pal.text_secondary,
                );
                let hints = parse_death_hints(cause);
                if hints.has_relic {
                    p.text(
                        Pos2::new(card.center().x, card.top() + 118.0),
                        Align2::CENTER_CENTER,
                        tr("desk.vitals.death_relic_hint"),
                        FontId::proportional(12.0),
                        pal.power,
                    );
                }
                let respawn_y = card.top() + if hints.has_relic { 138.0 } else { 122.0 };
                let hint = if hardcore {
                    tr("desk.vitals.hardcore_death_hint")
                } else {
                    death_respawn_hint(None).to_owned()
                };
                p.text(
                    Pos2::new(card.center().x, respawn_y),
                    Align2::CENTER_CENTER,
                    hint,
                    FontId::proportional(11.5),
                    pal.text_secondary,
                );

                let btn_gap = 12.0;
                let btn_w = (card_w - 48.0 - btn_gap) * 0.5;
                let btn_h = 36.0;
                let by = card.bottom() - btn_h - 20.0;
                let respawn_r = Rect::from_min_size(
                    Pos2::new(card.left() + 24.0, by),
                    egui::vec2(btn_w, btn_h),
                );
                let title_r = Rect::from_min_size(
                    Pos2::new(respawn_r.right() + btn_gap, by),
                    egui::vec2(btn_w, btn_h),
                );
                let primary_label = if hardcore {
                    tr("desk.vitals.btn_spectate")
                } else {
                    tr("desk.vitals.btn_respawn")
                };
                if modal_button_skin(
                    ui,
                    respawn_r,
                    &primary_label,
                    pal,
                    skin,
                    true,
                    focused == DeathFocus::Respawn,
                )
                .clicked()
                {
                    let act = if hardcore {
                        DeathAction::Spectate
                    } else {
                        DeathAction::Respawn
                    };
                    *self.death_ui.action.borrow_mut() = Some(act);
                }
                if modal_button_skin(
                    ui,
                    title_r,
                    &tr("desk.vitals.btn_title"),
                    pal,
                    skin,
                    false,
                    focused == DeathFocus::ReturnToTitle,
                )
                .clicked()
                {
                    *self.death_ui.action.borrow_mut() = Some(DeathAction::ReturnToTitle);
                }
            });
    }
}
