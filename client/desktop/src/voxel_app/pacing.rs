//! 体素局里跟出帧有关的设置：帧率上限、垂直同步、视距和线程。

use super::{shaders::startup_tier, Play};
use crate::overlay::HudInfo;
use mw_graphics::voxel::pack::Tier;
use mw_stream::StreamConfig;
use std::time::Instant;

impl Play {
    /// 按设置里的帧率上限和窗口焦点排定下一帧。
    pub(super) fn schedule_frame(&mut self, started: Instant) {
        let cap = self.pace_generation();
        // 看调试器时游戏在后面，照常出帧，看到的数据才是真的。只在失焦时查进程。
        self.pacer
            .stay_awake(!self.window.has_focus() && crate::debugger::running());
        crate::probe::session(self.net.as_ref(), self.host.is_some());
        self.pacer.finish_frame(started, Instant::now(), cap);
    }

    /// 开局时枚举可用音频输出设备并应用已保存设置。
    pub(super) fn init_settings(&mut self) {
        crate::render_host::fill_backend(&mut self.vui.ui.ui.settings, &*self.gpu);
        self.vui
            .ui
            .ui
            .set_audio_devices(crate::sfx::Sfx::list_output_devices());
        self.vui
            .ui
            .ui
            .set_sound_catalog(crate::sfx::Sfx::sound_catalog());
        self.apply_settings();
    }

    /// 进服回复带来的东西落到游戏里：远景种子；视距按服务端开放范围收，设置值更大时告诉玩家。
    pub(super) fn on_server_limits(&mut self) {
        let Some(session) = self.net.as_ref() else {
            return;
        };
        let land = session.far_land();
        crate::far_view::bind_remote(session, land.is_none());
        let far = land.as_ref().map(|l| (l.seed, l.version, l.flat));
        self.game
            .set_remote_far_landscape(far, land.and_then(|l| l.landscape));
        if session.open_radius().is_none() {
            return;
        }
        let wanted = self.vui.ui.ui.settings.render_distance.max(2) as i32;
        let tier = self.active_tier();
        let s = &self.vui.ui.ui.settings;
        let (capped, detail) = effective_view(tier, s.render_distance, s.detail_distance);
        self.sync_host_range(capped);
        let Some(open) = self.net.as_ref().and_then(|n| n.open_radius()) else {
            return;
        };
        let now = capped.min(open);
        if self.game.view_distance() == now {
            return;
        }
        self.game.set_view_distance(now, detail.min(now));
        self.gpu.fit_fog(now);
        if wanted > open && self.host.is_none() {
            let n = open.to_string();
            self.push_notice(mw_ui::i18n::tr_args("desk.net.view_limited", &[("n", &n)]));
        }
    }

    fn active_tier(&mut self) -> mw_graphics::voxel::pack::Tier {
        use crate::render_host::HostShaderTier;
        match self.gpu.active_tier() {
            HostShaderTier::Baseline => mw_graphics::voxel::pack::Tier::Baseline,
            HostShaderTier::Low => mw_graphics::voxel::pack::Tier::Low,
            HostShaderTier::Medium => mw_graphics::voxel::pack::Tier::Medium,
            HostShaderTier::High => mw_graphics::voxel::pack::Tier::High,
            HostShaderTier::Top => mw_graphics::voxel::pack::Tier::Top,
            HostShaderTier::Cinema => mw_graphics::voxel::pack::Tier::Cinema,
        }
    }

    /// 把设置里的垂直同步、光影、视距和音频选项应用到显示与音效后端。
    pub(super) fn apply_settings(&mut self) {
        self.apply_shaders();
        self.apply_quality();
        let tier = self.active_tier();
        crate::probe::set(self.vui.ui.ui.settings.dev_tools, self.gpu.as_ref());
        let fast = crate::fast_raster::enabled();
        let s = &self.vui.ui.ui.settings;
        let (radius, detail) = effective_view(tier, s.render_distance, s.detail_distance);
        // 单机的本地宿主跟着设置走。
        self.sync_host_range(radius);
        let s = &self.vui.ui.ui.settings;
        let vsync = s.vsync && !fast;
        let (bushy, cover, carpet) = decorations(s, fast);
        let tilt = s.accessibility.tilts_with_vehicle();
        let wanted_device = s.output_device.clone();
        // 联机时服务端开放到哪就看到哪，雾和远景跟着收。
        let open = self.net.as_ref().and_then(|n| n.open_radius());
        let radius = open.map_or(radius, |open| radius.min(open));
        let detail = detail.min(radius);
        self.present = self.gpu.set_vsync(vsync);
        self.game.set_view_distance(radius, detail);
        self.game
            .set_simulation_distance(s.simulation_distance.min(radius as u32));
        self.game.set_remote_sim_cap(
            self.net
                .as_ref()
                .and_then(|net| net.server_sim_distance())
                .map(u32::from),
        );
        self.game.set_bushy_leaves(bushy);
        self.game.set_ground_cover(cover);
        self.game.set_ground_carpet(carpet);
        self.particles.set_density(s.particles);
        self.game.set_vehicle_tilt(tilt);
        self.gpu.fit_fog(radius);
        self.overlay.sfx.apply_settings(s);
        crate::storage::sync_locale(&s.locale);
        if self.overlay.sfx.current_device() != wanted_device.as_deref() {
            match self.overlay.sfx.switch_device(wanted_device.as_deref()) {
                Ok(()) => self.vui.ui.ui.set_audio_notice(None),
                Err(err) => self.vui.ui.ui.set_audio_notice(Some(err)),
            }
            if let Some(msg) = self.overlay.sfx.take_notice() {
                self.set_notice(msg);
            }
        }
    }

    /// 本帧的垂直视野（度）：设置里的视野乘上疾跑的放大系数。
    pub(super) fn fov(&self, sprint_scale: f32) -> f32 {
        if self.command.active() {
            return mw_command::FOV_DEGREES;
        }
        let settings = &self.vui.ui.ui.settings;
        let widen = settings.accessibility.widens_on_sprint();
        settings.fov * if widen { sprint_scale } else { 1.0 } * self.game.spyglass_fov_scale()
    }

    /// 本帧交给界面库的输入。刚被叠加界面用掉的按键和文字不再往下传。
    /// `was_open` 是本帧开头有没有界面开着：这批输入发生时看到的画面。
    pub(super) fn egui_input(&mut self, was_open: bool) -> egui::RawInput {
        let mut raw = self.gui.take_egui_input(&self.window);
        self.gpu.map_pointer(&mut raw);
        raw.events.extend(crate::agent::take_egui_events());
        if !was_open && self.vui.ui.open() {
            drop_opening_press(&mut raw.events);
        }
        let victory = self.overlay.victory_open();
        if (self.overlay.take_swallow() | self.command.take_swallow()) && !victory {
            raw.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Ime(_)
                )
            });
        }
        raw
    }

    /// 远裁剪面：比加载半径多留一截，视距拉远时远景不被裁掉。
    pub(super) fn far(&self) -> f32 {
        let far = (self.game.view_distance() as f32 * 16. * 1.5).max(220.);
        // 大环和巨型建筑比地形看得远。
        let eye = self.game.player().body.pos;
        let far = far.max(self.game.giant_reach(eye));
        self.command.far().map_or(far, |f| f.max(far))
    }

    /// 帧率交给 HUD；左上角那一行只在设置里开了“显示帧率”或正在测试插帧时有。
    pub(super) fn show_fps(&self, hud: &mut HudInfo<'_>) {
        hud.fps_line = self.fps_line();
        hud.fps = self.display.fps();
    }
}

/// 本帧才打开的窗口不接打开它的那次按下：那一下已经用在世界里的方块上，
/// 再交给窗口会点中指针底下的格子（右键开工作台会把那一叠对半拿起）。
/// 之后到的松开事件没有对应的按下，界面不会动作。
fn drop_opening_press(events: &mut Vec<egui::Event>) {
    events.retain(|e| !matches!(e, egui::Event::PointerButton { pressed: true, .. }));
}

/// 蓬松树叶的范围（区块）。再远叶簇只剩几个像素，换回方块树叶省显卡。
pub(crate) const BUSHY_CHUNKS: i32 = 4;

fn decorations(s: &mw_ui::Settings, fast: bool) -> (i32, mw_stream::CoverRings, bool) {
    if fast {
        return (0, [0; 3], false);
    }
    let bushy = if s.bushy_leaves { BUSHY_CHUNKS } else { 0 };
    let carpet = s.block_pack != mw_ui::settings::BlockPack::Classic;
    (bushy, cover_range(s.shown_cover()), carpet)
}

/// 各档装饰草的三圈范围（区块）。稀疏档不画到最密一档。
fn cover_range(level: mw_ui::settings::GroundCover) -> mw_stream::CoverRings {
    use mw_ui::settings::GroundCover::*;
    match level {
        Off => [0; 3],
        Sparse => [5, 3, 0],
        Standard => mw_stream::cover_rings(9),
        Lush => mw_stream::cover_rings(14),
    }
}

/// 截图与测速工具用的装饰草范围：环境变量 `MW_COVER` 写档位名，缺省为标准。
pub(crate) fn cover_from_env() -> mw_stream::CoverRings {
    if crate::fast_raster::enabled() {
        return [0; 3];
    }
    cover_range(std::env::var("MW_COVER").unwrap_or_default().into())
}

/// 解析设置中的请求值。实际模拟线程数在读到存档配置后由宿主确定。
pub(super) fn requested_view(settings: &mw_ui::Settings) -> (mw_play::ThreadBudget, StreamConfig) {
    let mode = if settings.thread_auto {
        mw_play::ThreadMode::Auto
    } else {
        mw_play::ThreadMode::Manual {
            sim: settings.sim_threads.max(1) as usize,
            chunks: settings.chunk_threads.max(1) as usize,
        }
    };
    let budget = desktop_budget(
        mode,
        std::thread::available_parallelism().map_or(1, usize::from),
    );
    (budget, view_config_for(settings, budget.chunks))
}

// 至少四个逻辑核时优先给工场两条执行线程，仍给区块与主线程各留一条。
fn desktop_budget(mode: mw_play::ThreadMode, available: usize) -> mw_play::ThreadBudget {
    let mut budget = mode.resolve(available);
    if cfg!(feature = "factory")
        && mode == mw_play::ThreadMode::Auto
        && available >= 4
        && budget.sim == 1
    {
        budget.sim = 2;
        if budget.chunks > 1 {
            budget.chunks -= 1;
        } else {
            budget.reserved -= 1;
        }
    }
    budget
}

/// 低档光影面向低配设备，实际视距不超过该上限（区块）；不改动玩家已保存的设置值。
pub(crate) const LOW_VIEW_CHUNKS: i32 = 8;

/// 初次加载、改设置和服务端调整范围时使用同一套视距规则。
fn effective_view(tier: Tier, render_distance: u32, detail_distance: u32) -> (i32, i32) {
    let mut radius = render_distance.max(2) as i32;
    if tier == Tier::Low {
        radius = radius.min(LOW_VIEW_CHUNKS);
    }
    let detail = (crate::fast_raster::detail(detail_distance) as i32).min(radius);
    (radius, detail)
}

/// 按给定设置与区块线程数构造流式加载配置。
fn view_config_for(settings: &mw_ui::Settings, chunk_threads: usize) -> StreamConfig {
    let fast = crate::fast_raster::enabled();
    let tier = startup_tier(Tier::Baseline, settings.shaders, fast);
    let (radius_h, detail) =
        effective_view(tier, settings.render_distance, settings.detail_distance);
    let threads = chunk_threads.max(1);
    StreamConfig {
        threads,
        max_generating: threads * 4,
        ..StreamConfig::for_view(radius_h, detail, fast)
    }
}

#[cfg(test)]
mod tests;
