//! 领地大地图层、圈地编辑交互与星航 HUD 零绘制 / Stage 防撞回归测试。

use super::hud::HudInfo;
use super::map_claims::{ClaimsView, TeamSummary};
use super::space_hud::draw_space_hud;
use super::stage::{from_layout, to_layout};
use super::theme_bridge::HudPalette;
use super::Overlay;
use egui::{Pos2, Rect};
use mw_hudlayout::Stage;
use mw_play::{LaunchHudChip, SpaceDockBearing, SpaceHudMode, SpaceHudView};

fn sample_ring_hud() -> SpaceHudView {
    SpaceHudView {
        mode: SpaceHudMode::OrbitalRing,
        azimuth_rad: 1.25,
        ring_u: Some((96.0, 480.0)),
        nearby_docks: vec![SpaceDockBearing {
            name_key: "desk.space.orbit_target",
            rel_rad: 0.25,
            distance: 84.0,
            powered: true,
        }],
        gravity_g: 1.0,
        zero_g: false,
        mag_boots: false,
        vacuum: true,
        oxygen_ratio: 0.18,
        pressure_kpa: 82.0,
        launch: Some(LaunchHudChip {
            phase_key: "desk.space.launch_count",
            countdown_sec: Some(9.0),
            fuel_ratio: 1.0,
            held: false,
            target_dock_key: Some("desk.space.orbit_target"),
        }),
    }
}

#[test]
fn non_space_dimension_has_zero_draw_and_zero_stage_entries() {
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let raw = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let mut count = usize::MAX;
    let out = ctx.run_ui(raw, |root| {
        let p = root.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            "sp-none".into(),
        ));
        let pal = HudPalette::for_look(mw_ui::skin::Look::Dark);
        let mut stage = Stage::new(to_layout(screen), 4.0);
        draw_space_hud(&p, &mut stage, &pal, screen, None, 0.0, false);
        count = stage.entries().len();
    });
    assert_eq!(count, 0);
    assert!(out.shapes.is_empty());
}

#[test]
fn orbital_ring_hud_registers_non_overlapping_stage_entries() {
    let ctx = egui::Context::default();
    let view = sample_ring_hud();
    for (w, h) in [(1280.0, 800.0), (844.0, 390.0)] {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h));
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |root| {
            let p = root
                .ctx()
                .layer_painter(egui::LayerId::new(egui::Order::Foreground, "sp-on".into()));
            let pal = HudPalette::for_look(mw_ui::skin::Look::Dark);
            let mut stage = Stage::new(to_layout(screen), 4.0);
            draw_space_hud(&p, &mut stage, &pal, screen, Some(&view), 0.3, false);
            let entries = stage.entries();
            assert_eq!(entries.len(), 3);
            for i in 0..entries.len() {
                for j in (i + 1)..entries.len() {
                    assert!(!from_layout(entries[i].rect).intersects(from_layout(entries[j].rect)));
                }
            }
        });
    }
}

#[test]
fn full_map_claim_edit_toggles_claim_and_unclaim_on_clicked_chunk() {
    let mut overlay = Overlay::new(None);
    overlay.map.open = true;
    overlay.map.claim_edit = true;
    overlay.map.hover = Some((640.0, 400.0));
    let info = HudInfo {
        pos: glam::DVec3::new(0.5, 64.0, 0.5),
        biome: "平原",
        yaw: 0.,
        pitch: 0.,
        creative: false,
        flying: false,
        sprinting: false,
        speed: 0.,
        speed_scale: 1.,
        cruise: None,
        loaded: 0,
        meshes: 0,
        notice: None,
        build: "t",
        present: "",
        frame_ms: 0.,
        gpu_ms: None,
        vitals: None,
        hunger: None,
        hotbar: None,
        gui_scale: 1.,
        fps_line: None,
        fps: 60.,
        prompt_hint: None,
        dash: Vec::new(),
        vehicle_hud: None,
        in_lava: false,
        hurt_flash: 0.,
        extra: Vec::new(),
        look: mw_ui::skin::Look::Dark,
        reduced_motion: false,
        has_xp: false,
        look_rect: None,
        touch_rects: Vec::new(),
        combat: None,
        toasts: Vec::new(),
        toast_queued: 0,
        frozen_badge: None,
        space_hud: None,
        phase_sec: 0.0,
        skin: None,
    };
    // 联机队列校验：未圈区块发 /claim，已圈区块发 /unclaim。
    overlay.net = Some(super::NetHudState::connecting());
    let first = overlay.toggle_claim_at_hover((1280.0, 800.0), &info);
    assert!(first.is_some());
    assert_eq!(overlay.take_remote_claims(), vec!["/claim 0 0"]);

    overlay.claims.set_view_for_test(ClaimsView {
        rects: vec![(0, 0, 16, 16, "north".into())],
        team: Some(TeamSummary {
            team_id: 1,
            name: "north".into(),
            public: false,
            used: 1,
            cap: 16,
            members: vec![(1, true)],
        }),
    });
    let second = overlay.toggle_claim_at_hover((1280.0, 800.0), &info);
    assert!(second.is_some());
    assert_eq!(overlay.take_remote_claims(), vec!["/unclaim 0 0"]);
}

#[cfg(feature = "claims")]
#[test]
fn singleplayer_claim_command_updates_map_view_and_persists() {
    use mw_play::VoxelGame;
    use mw_stream::StreamConfig;
    let dir = std::env::temp_dir().join(format!("mw-sp-claims-s11-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(Some(dir.clone()), 7, cfg.clone()).unwrap();
    let mut overlay = Overlay::new(Some(dir.clone()));
    assert!(overlay.claims.try_queue("/team north"));
    assert!(overlay.claims.try_queue("/claim -1 2"));
    overlay.run_pending_claims(&mut game);
    assert_eq!(
        overlay.claims.view().rects,
        vec![(-16, 32, 16, 16, "north".into())]
    );
    assert_eq!(
        overlay
            .claims
            .view()
            .team
            .as_ref()
            .map(|t| (t.name.as_str(), t.used)),
        Some(("north", 1))
    );
    drop(game);

    let mut reopened = VoxelGame::open(Some(dir.clone()), 7, cfg).unwrap();
    overlay.refresh_claims(&mut reopened);
    assert_eq!(
        overlay.claims.view().rects,
        vec![(-16, 32, 16, 16, "north".into())]
    );
    assert!(overlay.claims.try_queue("/unclaim -1 2"));
    overlay.run_pending_claims(&mut reopened);
    assert!(overlay.claims.view().rects.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
