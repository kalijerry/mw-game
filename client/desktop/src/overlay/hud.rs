//! 常驻 HUD：状态条、提示、语义 Toast 栈、战斗反馈与小地图仪表组。
//! F3 调试卡片已拆至 `debug_draw.rs`。

use super::theme_bridge::{mono_font, paint_hud_skin, HudPalette};
use super::Overlay;
use egui::{Align2, Color32, FontId, LayerId, Order, Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::i18n::tr;
use mw_ui::skin::Look;
use mw_ui::NoticeLevel;

/// 单条语义 Toast 展示项（最多同时堆叠 3 条）。
#[derive(Clone, Debug)]
pub struct ToastView {
    pub text: String,
    pub level: NoticeLevel,
    pub alpha: f32,
    pub offset_x: f32,
    pub count: u32,
}

/// 画 HUD 需要的游戏状态，每帧由窗口循环填好。
pub struct HudInfo<'a> {
    pub pos: glam::DVec3,
    pub biome: &'a str,
    pub yaw: f32,
    pub pitch: f32,
    pub creative: bool,
    pub flying: bool,
    pub sprinting: bool,
    pub speed: f32,
    pub speed_scale: f32,
    pub cruise: Option<(f32, bool, Option<mw_player::CruiseLimit>)>,
    pub loaded: usize,
    pub meshes: usize,
    pub notice: Option<&'a str>,
    pub build: &'a str,
    pub present: &'a str,
    pub frame_ms: f32,
    pub gpu_ms: Option<f32>,
    pub vitals: Option<mw_play::VitalsView>,
    pub hunger: Option<mw_play::HungerView>,
    pub hotbar: Option<Rect>,
    pub gui_scale: f32,
    pub fps_line: Option<String>,
    pub fps: f32,
    pub prompt_hint: Option<String>,
    pub dash: Vec<super::dash_draw::DashLine>,
    /// 四模矢量平视驾驶舱 HUD 视图模型（未驾驶载具时为 `None`）。
    pub vehicle_hud: Option<mw_ui::vehicle_hud::VehicleHudModel>,
    pub in_lava: bool,
    /// 指挥台打开时左下角工程队卡的顶边（逻辑像素，上一帧的实际位置）；关着时为 None。
    pub command_card_top: Option<f32>,
    pub hurt_flash: f32,
    pub extra: Vec<String>,
    /// 当前外观主题（默认暗色「暮锻」，与 `mw-ui` 同步切换）。
    pub look: Look,
    /// 「减弱动态效果」无障碍设置。
    pub reduced_motion: bool,
    /// 累计历练（创造模式或为 0 时为 None，收回间距）及对应等级与进度比例（0.0..=1.0）。
    pub xp_total: Option<u64>,
    pub xp_level: u32,
    pub xp_ratio: f32,
    /// `mw-ui::look_card` 占用的逻辑矩形（登记进 `Stage` 防撞）。
    pub look_rect: Option<Rect>,
    /// 现有触屏按钮边界矩形（仅 `touch.seen()` 时填入并登记进 `Stage`）。
    pub touch_rects: Vec<Rect>,
    /// 轻量战斗反馈快照（`combat` 特性关闭或脱战时为 `None`）。
    pub combat: Option<mw_play::CombatHudView>,
    /// 堆叠语义 Toast 队列（至多 3 条）与排队余量。
    pub toasts: Vec<ToastView>,
    pub toast_queued: usize,
    /// 独立的时间暂停常驻状态徽章（不占用普通 Toast 位）。
    pub frozen_badge: Option<&'a str>,
    /// 轨道大环/太空漫步/发射场只读星航 HUD 快照（普通地表为 `None`，严格零绘制）。
    pub space_hud: Option<mw_play::SpaceHudView>,
    /// 当前会话流逝秒数（用于低氧等呼吸预警相位）。
    pub phase_sec: f32,
    /// 当前生效的材质包界面皮肤（为 `None` 时回退内置几何绘制）。
    pub skin: Option<std::sync::Arc<mw_uipaint::GuiSkin>>,
    /// 当前会话是否为未启用工业工厂包的纯底座模式。
    pub pure_base: bool,
    /// 只读底座四幕主线 HUD 视图（未同步时为 `None`）。
    pub mainline: Option<mw_ui::mainline::MainlineHudView>,
    /// 只读废城探险 HUD 视图（未同步时为 `None`）。
    pub expedition: Option<mw_ui::expedition::ExpeditionHudView>,
    /// 只读魔法玩法包进度与失稳预警视图（未同步时为 `None`）。
    pub magic: Option<mw_ui::magic_hud::MagicHudView>,
    /// 只读农牧生态进度 HUD 视图（未同步时为 `None`）。
    pub bio: Option<mw_ui::bio_hud::BioHudView>,
}

impl HudInfo<'_> {
    /// 按 `mw_mod_player::xp_level` 曲线把累计历练换算为 `(等级, 进度比例)`。
    pub(crate) fn xp_level_progress(total_xp: u64) -> (u32, f32) {
        use super::vitals_layout::{level_from_xp, level_progress_ratio};
        (level_from_xp(total_xp), level_progress_ratio(total_xp))
    }
}

/// 八方位名称。
pub fn facing(yaw: f32) -> String {
    const KEYS: [&str; 8] = [
        "desk.hud.dir.n",
        "desk.hud.dir.ne",
        "desk.hud.dir.e",
        "desk.hud.dir.se",
        "desk.hud.dir.s",
        "desk.hud.dir.sw",
        "desk.hud.dir.w",
        "desk.hud.dir.nw",
    ];
    let deg = yaw.to_degrees().rem_euclid(360.);
    tr(KEYS[((deg + 22.5) / 45.) as usize % 8])
}

pub(super) fn label_pal(
    p: &Painter,
    pal: &HudPalette,
    at: Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
    color: Color32,
) -> Rect {
    let galley = p.layout_no_wrap(text.to_string(), FontId::proportional(size), color);
    let rect = anchor.anchor_size(at, galley.size());
    super::goal::paint_chip(p, rect.expand2(super::goal::LABEL_PAD), pal, false);
    p.galley(rect.min, galley, color);
    rect
}

fn draw_prompt_chip(
    p: &Painter,
    stage: &mut Stage,
    pal: &HudPalette,
    skin: Option<&mw_uipaint::GuiSkin>,
    screen: Rect,
    hint: &str,
) {
    let pad = super::goal::LABEL_PAD;
    let color = pal.text_secondary;
    let g = p.layout_no_wrap(hint.to_owned(), FontId::proportional(12.0), color);
    let sz = g.size() + pad * 2.0;
    let min = Pos2::new(screen.right() - 12.0 - sz.x, screen.bottom() - 12.0 - sz.y);
    let want = super::stage::to_layout(Rect::from_min_size(min, sz));
    let placed =
        super::stage::from_layout(stage.place("prompt_hint", Layer::Info, want, Shift::Up));
    paint_hud_skin(p, placed, pal, skin, "panel_hud", pal.r1, None);
    p.galley(placed.min + pad, g, color);
}

impl Overlay {
    pub fn draw(&self, ctx: &egui::Context, info: &HudInfo) {
        let pal = HudPalette::for_look(info.look);
        let p = ctx.layer_painter(LayerId::new(Order::Foreground, "mw-hud".into()));
        let screen = ctx.content_rect();
        if !self.map.open && !info.vitals.is_some_and(|v| v.dead) {
            self.draw_hurt_veil(ctx, screen, info.hurt_flash);
        }
        if info.in_lava {
            self.draw_lava_veil(&p, screen);
        }
        if self.map.open {
            self.draw_full_map(ctx, &p, &pal, info);
            let mut stage = super::stage::hud_stage(screen, default_hotbar(screen), info);
            self.draw_scene_hint(&p, &mut stage, &pal);
            self.draw_popups(ctx, &pal, (info.pos.x, info.pos.z));
            return;
        }
        let hotbar = info.hotbar.unwrap_or_else(|| default_hotbar(screen));
        let mut stage = super::stage::hud_stage(screen, hotbar, info);
        super::stage::reserve_look_card(&mut stage, info.look_rect);
        super::stage::reserve_touch(&mut stage, &info.touch_rects);
        if self.shown {
            let mut y = 12.;
            let show_mini = self.minimap && !self.window_open && !self.limits.no_minimap;
            if show_mini {
                y = self.draw_minimap(ctx, &p, &pal, info, &mut stage);
            }
            if !self.window_open {
                self.draw_net_badge(&p, &mut stage, &pal, screen, y);
                super::space_hud::draw_space_hud(
                    &p,
                    &mut stage,
                    &pal,
                    screen,
                    info.space_hud.as_ref(),
                    info.phase_sec,
                    info.reduced_motion,
                );
            }
            if !self.debug {
                if let Some(text) = &info.fps_line {
                    let g = p.layout_no_wrap(text.clone(), mono_font(12.5), pal.text_primary);
                    let outer = Rect::from_min_size(
                        Pos2::new(12., 12.),
                        g.size() + super::goal::LABEL_PAD * 2.0,
                    );
                    paint_hud_skin(
                        &p,
                        outer,
                        &pal,
                        info.skin.as_deref(),
                        "panel_hud",
                        pal.r1,
                        None,
                    );
                    p.galley(outer.min + super::goal::LABEL_PAD, g, pal.text_primary);
                    stage.reserve("fps", Layer::Hud, super::stage::to_layout(outer));
                }
            }
            self.draw_goal(ctx, &p, &mut stage, &pal, info);
            self.draw_status(&p, &mut stage, &pal, info);
            self.draw_speed_dial(&p, &mut stage, &pal);
            if let Some(hint) = info.prompt_hint.as_deref() {
                draw_prompt_chip(&p, &mut stage, &pal, info.skin.as_deref(), screen, hint);
            }
            self.draw_subtitles(&p, &mut stage, &pal, screen, info);
            if let Some(v) = info.vitals.as_ref().filter(|v| !v.dead) {
                let xp_ratio = info.xp_total.map(|_| info.xp_ratio.clamp(0.0, 1.0));
                self.draw_vitals(
                    &p,
                    &pal,
                    info.skin.as_deref(),
                    hotbar,
                    info.gui_scale.max(0.5),
                    v,
                    info.hunger.as_ref(),
                    xp_ratio,
                    info.xp_level,
                    info.hurt_flash,
                    info.reduced_motion,
                );
            }
            if self.debug {
                self.draw_debug(&p, &mut stage, &pal, info);
            }
            // 生命条登记过位置了，提示排在它们上面。
            self.draw_scene_hint(&p, &mut stage, &pal);
            super::combat_draw::draw_combat(
                &p,
                &mut stage,
                &pal,
                info.skin.as_deref(),
                info.combat.as_ref(),
                info.reduced_motion,
            );
            if let Some(trial) = info.combat.as_ref().and_then(|c| c.trial.as_ref()) {
                super::combat_victory::draw_trial_banner(ctx, &mut stage, info, trial);
            }
            self.draw_mainline_boss(ctx, &mut stage, info);
            self.draw_expedition_hud(ctx, &mut stage, info);
            self.draw_magic_hud(ctx, &mut stage, info);
            self.draw_magic_warp_banner(ctx, &mut stage, info);
            self.draw_bio_hud(ctx, &mut stage, info);
            self.draw_tools(&p, &mut stage, &pal);
            self.draw_locator_bar(&p, &pal, hotbar, info);
            super::toast_draw::draw_toasts(&p, &mut stage, &pal, info, self.window_open);
            self.draw_advancement_toasts(&p, &mut stage, &pal, info.reduced_motion);
        }
        if info.vitals.is_some_and(|v| v.dead) {
            self.draw_death(ctx, screen, &pal, info.skin.as_deref(), info.pos);
        }
        // 死亡画面的暗角与这层同级，会盖住聊天栏里的死因；死了就把聊天抬高一层。
        let chat = match info.vitals.is_some_and(|v| v.dead) {
            true => ctx.layer_painter(LayerId::new(Order::Tooltip, "mw-chat-dead".into())),
            false => p.clone(),
        };
        self.draw_chat(&chat, &mut stage, &pal, info.command_card_top);
        self.draw_net_overlays(ctx, &p, &pal, screen);
        self.draw_popups(ctx, &pal, (info.pos.x, info.pos.z));
        self.draw_mainline_victory(ctx, info);
        self.draw_magic_victory(ctx, info);
        self.draw_bio_victory(ctx, info);
        self.draw_combat_victory(ctx, info);
    }
}

fn default_hotbar(screen: Rect) -> Rect {
    let h = mw_ui::hud::HOTBAR_SLOT;
    let w = 9. * h;
    Rect::from_min_size(
        Pos2::new(screen.center().x - w / 2., screen.bottom() - h - 8.),
        egui::vec2(w, h),
    )
}

#[cfg(test)]
mod tests {
    use super::facing;
    #[test]
    fn eight_directions() {
        assert_eq!(facing(0.), "北");
        assert_eq!(facing(90f32.to_radians()), "东");
        assert_eq!(facing(180f32.to_radians()), "南");
        assert_eq!(facing(-90f32.to_radians()), "西");
        assert_eq!(facing(45f32.to_radians()), "东北");
        assert_eq!(facing(359f32.to_radians()), "北");
    }
}
