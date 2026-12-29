//! 把游戏状态整理成 HUD 要显示的信息。

use crate::{gameui::GameUi, overlay::HudInfo, survival::Mode};
use mw_play::VoxelGame;

fn hud_xp(mode: Mode, progress: mw_items::PlayerProgress) -> Option<u64> {
    (mode != Mode::Creative && progress.total_xp_earned > 0).then_some(progress.total_xp_earned)
}

fn hud_xp_state(mode: Mode, progress: mw_items::PlayerProgress) -> (Option<u64>, u32, f32) {
    match hud_xp(mode, progress) {
        Some(total) => {
            let (level, ratio) = HudInfo::xp_level_progress(total);
            (Some(total), level, ratio)
        }
        None => (None, 0, 0.0),
    }
}

pub fn hud_info<'a>(
    game: &VoxelGame,
    ui: &GameUi,
    notice: Option<&'a str>,
    perf: (&'a str, f32, Option<f32>),
    in_lava: bool,
) -> HudInfo<'a> {
    let player = game.player();
    let body = &player.body;
    let stats = game.stats();
    let (xp_total, xp_level, xp_ratio) = hud_xp_state(ui.mode(), game.player_progress());
    HudInfo {
        pos: body.pos,
        biome: game.biome_label_at(mw_player::cell_at(body.pos)),
        yaw: player.look.yaw,
        pitch: player.look.pitch,
        creative: ui.mode() == Mode::Creative,
        flying: body.flying,
        sprinting: body.sprinting,
        speed: glam::Vec2::new(body.vel.x, body.vel.z).length(),
        speed_scale: game.speed_scale(),
        cruise: game.cruise_view(),
        loaded: stats.loaded,
        meshes: stats.live_meshes,
        notice,
        build: env!("CARGO_PKG_VERSION"),
        present: perf.0,
        frame_ms: perf.1,
        gpu_ms: perf.2,
        hunger: Some(game.hunger_view()).filter(|h| h.max > 0 && ui.mode() != Mode::Creative),
        vitals: Some(game.vitals_view()).filter(|v| v.dead || ui.mode() != Mode::Creative),
        hotbar: ui.hotbar_bounds(),
        gui_scale: ui.scale(),
        fps_line: None,
        fps: 0.,
        prompt_hint: None,
        dash: Vec::new(),
        vehicle_hud: None,
        in_lava,
        hurt_flash: 0.,
        command_card_top: None,
        extra: Vec::new(),
        look: ui.ui.settings.look(),
        reduced_motion: ui.ui.settings.accessibility.reduced_motion,
        xp_total,
        xp_level,
        xp_ratio,
        look_rect: ui.look_bounds(),
        touch_rects: Vec::new(),
        combat: None,
        toasts: Vec::new(),
        toast_queued: 0,
        frozen_badge: None,
        space_hud: game.space_hud_view(),
        phase_sec: 0.0,
        skin: ui.skin(),
        pure_base: game.is_pure_base_mainline(),
        mainline: crate::overlay::mainline_hud_view(game.mainline_hud()),
        expedition: crate::overlay::expedition_hud_view(game.expedition_hud()),
        magic: crate::overlay::magic_hud_view(game.magic_hud(), false),
        bio: crate::overlay::bio_hud_view(game.bio_hud(), false),
        status_effects: game.status_effects_view(),
    }
}

/// 组装 F3 面板的体素渲染统计行。
pub fn render_stats_line(stats: crate::render_host::HostVoxelStats) -> String {
    mw_ui::i18n::tr_args(
        "desk.flow.render_line",
        &[
            ("visible", &stats.visible_chunks.to_string()),
            ("drawn", &stats.drawn_chunks.to_string()),
            ("truncated", &stats.truncated_chunks.to_string()),
            ("draws", &stats.draw_calls.to_string()),
            ("pages", &stats.arena_pages.to_string()),
        ],
    )
}

/// 组装 F3 面板的线程预算与世界配置行。
pub fn threads_line(game: &VoxelGame, auto: bool) -> String {
    let b = game.thread_budget();
    let sim = b.sim;
    #[cfg(feature = "factory")]
    let sim = sim.max(game.industry_threads());
    let mode = mw_ui::i18n::tr(if auto {
        "settings.val.auto"
    } else {
        "settings.val.manual"
    });
    let profile = mw_ui::i18n::tr(match game.profile.sim {
        mw_play::SimMode::Stable => "ui.title.profile_stable",
        mw_play::SimMode::Test => "ui.title.profile_test",
    });
    mw_ui::i18n::tr_args(
        "desk.flow.threads_line",
        &[
            ("sim", &sim.to_string()),
            ("chunks", &b.chunks.to_string()),
            ("reserved", &b.reserved.to_string()),
            ("mode", &mode),
            ("profile", &profile),
        ],
    )
}

#[test]
fn xp_uses_lifetime_earnings_and_hides_in_creative() {
    let mut progress = mw_items::PlayerProgress::default();
    assert_eq!(hud_xp(Mode::Survival, progress), None);
    assert_eq!(hud_xp_state(Mode::Survival, progress), (None, 0, 0.0));
    progress.award_xp(75);
    assert!(progress.spend_xp(75));
    assert_eq!(hud_xp(Mode::Survival, progress), Some(75));
    let (total, level, ratio) = hud_xp_state(Mode::Survival, progress);
    assert_eq!(total, Some(75));
    assert_eq!(level, 6);
    assert!((ratio - 3.0 / 19.0).abs() < 1e-6);
    assert_eq!(hud_xp(Mode::Creative, progress), None);
    assert_eq!(hud_xp_state(Mode::Creative, progress), (None, 0, 0.0));
}

#[test]
fn lava_veil_follows_the_rendered_camera_across_view_changes() {
    use crate::voxel_view::Immersion;
    use mw_player::{cell_at, ViewMode};
    use mw_world::{BlockPos, BlockRegistry, AIR};

    let mut game = crate::test_world::standing();
    let ui = GameUi::new(mw_ui::Settings::default()).unwrap();
    let lava = game.registry().lookup("base:lava").unwrap();
    let eye = game.player().camera().eye;
    let camera = |game: &VoxelGame, mode| game.render_view(mode, eye, glam::Vec3::Z).0;
    let block = |at| {
        let p = cell_at(at);
        BlockPos::new(p.x, p.y, p.z)
    };
    let head = block(eye);
    let back = block(camera(&game, ViewMode::Back));
    assert_ne!(head, back);
    let check = |game: &VoxelGame, mode, expected| {
        let state = Immersion::at(game, camera(game, mode));
        let hud = hud_info(game, &ui, None, ("", 0., None), state.in_lava);
        assert_eq!(hud.in_lava, expected, "{mode:?}");
        assert_eq!(hud.pos, game.player().body.pos);
    };

    game.set_block(head, lava).unwrap();
    check(&game, ViewMode::First, true);
    check(&game, ViewMode::Back, false);
    game.set_block(head, AIR).unwrap();
    game.set_block(back, lava).unwrap();
    check(&game, ViewMode::Back, true);
    check(&game, ViewMode::First, false);
}
