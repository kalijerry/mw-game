//! S06 验收回归测试：4 组视口全元素 `Stage` 零重叠、不越界（含 `touch` / `speed_dial` / `probe_panel`）。

use super::combat_draw::draw_combat;
use super::hud::HudInfo;
use super::probe_panel::probe_rect;
use super::stage::{from_layout, reserve_look_card, reserve_touch, to_layout};
use super::theme_bridge::HudPalette;
use egui::{LayerId, Order, Pos2, Rect};
use mw_hudlayout::{Layer, Shift};
use mw_play::{CombatHudView, EliteTargetView};
use mw_ui::skin::Look;

fn empty_info(look: Look) -> HudInfo<'static> {
    HudInfo {
        pos: glam::DVec3::new(12.0, 64.0, -8.0),
        biome: "平原",
        yaw: 0.0,
        pitch: 0.0,
        creative: false,
        flying: false,
        sprinting: false,
        speed: 0.0,
        speed_scale: 1.0,
        cruise: None,
        loaded: 0,
        meshes: 0,
        notice: None,
        build: "test",
        present: "",
        frame_ms: 0.0,
        gpu_ms: None,
        vitals: None,
        hunger: None,
        hotbar: None,
        gui_scale: 1.0,
        fps_line: Some("60 FPS".into()),
        fps: 60.0,
        prompt_hint: Some("E 背包 · Esc 菜单".into()),
        dash: Vec::new(),
        vehicle_hud: None,
        in_lava: false,
        hurt_flash: 0.0,
        extra: Vec::new(),
        look,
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
    }
}

#[test]
fn all_four_viewports_keep_stage_entries_in_bounds_and_disjoint() {
    let ctx = egui::Context::default();
    let elite = EliteTargetView {
        name: "精英游荡者".into(),
        affixes: vec!["base:affix_sturdy".into(), "base:affix_swift".into()],
        hp: 36,
        max_hp: 40,
    };
    let combat = CombatHudView {
        hit_arc: Some((0.8, 0.7)),
        shield: Some((12, 20, true)),
        elite: Some(elite),
    };
    let vitals = mw_play::VitalsView {
        health: 16,
        max_health: 20,
        armor: 8,
        air_ms: 8_000,
        max_air_ms: 15_000,
        burning: false,
        dead: false,
        ..mw_play::VitalsView::default()
    };
    let hunger = mw_play::HungerView {
        bar: 16,
        max: 20,
        saturation: 4_000,
        shaking: false,
        eating: 0.0,
        intensity: mw_play::Intensity::Standard,
    };
    for (w, h) in [
        (1280.0, 800.0),
        (960.0, 540.0),
        (844.0, 390.0),
        (640.0, 360.0),
    ] {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h));
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |root| {
            let p = root
                .ctx()
                .layer_painter(LayerId::new(Order::Foreground, "stage-matrix".into()));
            let pal = HudPalette::for_look(Look::Dark);
            let slot = mw_ui::hud::HOTBAR_SLOT;
            let hotbar = Rect::from_min_size(
                Pos2::new(screen.center().x - 4.5 * slot, screen.bottom() - slot - 8.0),
                egui::vec2(9.0 * slot, slot),
            );
            let mut info = empty_info(Look::Dark);
            info.vitals = Some(vitals);
            info.hunger = Some(hunger);
            let mut stage = super::stage::hud_stage(screen, hotbar, &info);
            // 顶部居中 look_card
            let look_rect = Rect::from_min_size(
                Pos2::new(screen.center().x - 90.0, 10.0),
                egui::vec2(180.0, 44.0),
            );
            reserve_look_card(&mut stage, Some(look_rect));
            // 触屏 4 按钮边界
            let side = super::map_draw::mini_side(h);
            let touch_rects = vec![
                Rect::from_center_size(Pos2::new(w - 64.0, h - 84.0), egui::vec2(56.0, 56.0)),
                Rect::from_center_size(Pos2::new(w - 64.0, h - 156.0), egui::vec2(56.0, 56.0)),
                Rect::from_center_size(Pos2::new(w - 60.0 - side, 44.0), egui::vec2(56.0, 56.0)),
                Rect::from_center_size(Pos2::new(w - 60.0 - side, 116.0), egui::vec2(56.0, 56.0)),
            ];
            reserve_touch(&mut stage, &touch_rects);
            // 右上小地图 + 整合仪表胶囊
            let mini = Rect::from_min_size(
                Pos2::new(screen.right() - side - 12.0, 12.0),
                egui::vec2(side, side),
            )
            .expand(3.0);
            stage.reserve("minimap", Layer::Hud, to_layout(mini));
            let clock = Rect::from_min_size(
                Pos2::new(screen.right() - 12.0 - 110.0, mini.bottom() + 6.0),
                egui::vec2(110.0, 48.0),
            );
            stage.reserve("clock", Layer::Hud, to_layout(clock));
            let badge = Rect::from_min_size(
                Pos2::new(screen.right() - 12.0 - 120.0, clock.bottom() + 5.0),
                egui::vec2(120.0, 20.0),
            );
            stage.reserve("net_badge", Layer::Hud, to_layout(badge));
            // 左上目标卡
            let _ = super::goal::draw_goal_card(
                &p,
                &mut stage,
                &pal,
                None,
                ("goal_title", "goal_body"),
                "开局目标 1/10",
                "砍树并合成木板和工作台。",
                260.0,
            )
            .expect("goal card should draw");
            // 精英血条（避让 look_card）
            draw_combat(&p, &mut stage, &pal, None, Some(&combat), false);
            // 探针面板（动态锚定，不重叠右上仪表组 / look_card / elite_bar）
            let probe = probe_rect(&mut stage, 140.0, 320.0);
            assert!(
                probe.left() >= 0.0 && probe.right() <= w + 0.5 && probe.bottom() <= h + 0.5,
                "{w}x{h}: probe out of bounds: {probe:?}"
            );
            // peek、speed_dial、status、prompt_hint、notice
            let peek_want = Rect::from_min_size(
                Pos2::new(screen.center().x - 80.0, 12.0),
                egui::vec2(160.0, 38.0),
            );
            let _ = stage.place("peek", Layer::Info, to_layout(peek_want), Shift::Down);
            let status_want =
                Rect::from_min_size(Pos2::new(12.0, h - 36.0), egui::vec2(120.0, 22.0));
            let _ = stage.place("status", Layer::Info, to_layout(status_want), Shift::Up);
            let hint_want =
                Rect::from_min_size(Pos2::new(w - 140.0, h - 32.0), egui::vec2(128.0, 20.0));
            let _ = stage.place("prompt_hint", Layer::Info, to_layout(hint_want), Shift::Up);
            let dial_want = Rect::from_center_size(
                Pos2::new(screen.center().x, screen.center().y + 92.0),
                egui::vec2(260.0, 96.0),
            );
            let _ = stage.place("speed_dial", Layer::Info, to_layout(dial_want), Shift::Down);
            let notice_want = Rect::from_min_size(
                Pos2::new(screen.center().x - 100.0, h - 130.0),
                egui::vec2(200.0, 28.0),
            );
            let _ = stage.place("notice", Layer::Toast, to_layout(notice_want), Shift::Up);

            // 验证全部已登记元素位于屏幕边界内。
            for e in stage.entries() {
                let r = from_layout(e.rect);
                assert!(
                    r.left() >= -1.0
                        && r.top() >= -1.0
                        && r.right() <= w + 1.0
                        && r.bottom() <= h + 1.0,
                    "{w}x{h}: {} out of bounds: {r:?}",
                    e.id
                );
            }
            // 严格查存在，禁止静默跳过。
            let req = |id: &str| {
                stage
                    .entries()
                    .iter()
                    .find(|e| e.id == id)
                    .map(|e| from_layout(e.rect))
                    .unwrap_or_else(|| panic!("{w}x{h}: missing stage entry {id}"))
            };
            let pairs: &[(&str, &str)] = &[
                ("look_card", "elite_bar"),
                ("look_card", "peek"),
                ("elite_bar", "peek"),
                ("probe_panel", "minimap"),
                ("probe_panel", "clock"),
                ("probe_panel", "net_badge"),
                ("probe_panel", "look_card"),
                ("probe_panel", "elite_bar"),
                ("crosshair", "hotbar"),
                ("crosshair", "speed_dial"),
                ("goal_title", "crosshair"),
                ("goal_body", "crosshair"),
                ("goal_title", "minimap"),
                ("goal_body", "minimap"),
                ("hearts", "hotbar"),
                ("armor", "hearts"),
                ("hunger", "hotbar"),
                ("air", "hunger"),
                ("status", "hotbar"),
                ("status", "touch_0"),
                ("prompt_hint", "hotbar"),
                ("prompt_hint", "touch_0"),
                ("prompt_hint", "touch_1"),
                ("notice", "speed_dial"),
            ];
            for (a, b) in pairs {
                let (ra, rb) = (req(a), req(b));
                assert!(
                    !to_layout(ra).overlaps(&to_layout(rb)),
                    "{w}x{h}: {a} {ra:?} overlaps {b} {rb:?}"
                );
            }
            // 确认 4 个触屏按钮都已登记且不压住 prompt_hint。
            for id in ["touch_0", "touch_1", "touch_2", "touch_3"] {
                let _ = req(id);
            }
        });
    }
}

#[test]
fn window_open_hides_goal_and_trial_across_viewports() {
    let ctx = egui::Context::default();
    let info = empty_info(Look::Dark);
    let pal = HudPalette::for_look(info.look);
    let mut o = super::Overlay::new(None);
    for (w, h) in [(2560.0, 1600.0), (1280.0, 720.0), (640.0, 360.0)] {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h));
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |root| {
            let p = root
                .ctx()
                .layer_painter(LayerId::new(Order::Foreground, "goal-window-open".into()));
            let cross = super::stage::crosshair_rect(screen);
            for is_trial in [false, true] {
                o.trial = is_trial.then(|| ("vehicle", Some("note".into())));
                let ids = if is_trial {
                    ("trial_title", "trial_body")
                } else {
                    ("goal_title", "goal_body")
                };
                o.window_open = false;
                let mut closed = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
                closed.reserve("crosshair", Layer::World, to_layout(cross));
                o.draw_goal(&p, &mut closed, &pal, &info);
                for id in [ids.0, ids.1] {
                    let r = closed
                        .entries()
                        .iter()
                        .find(|e| e.id == id)
                        .map(|e| from_layout(e.rect))
                        .unwrap_or_else(|| panic!("{w}x{h}: missing {id}"));
                    assert!(screen.contains_rect(r), "{w}x{h}: {id} {r:?} out of bounds");
                    assert!(!r.intersects(cross), "{w}x{h}: {id} overlaps crosshair");
                }
                o.window_open = true;
                let mut opened = mw_hudlayout::Stage::new(to_layout(screen), 4.0);
                o.draw_goal(&p, &mut opened, &pal, &info);
                assert!(
                    opened.entries().is_empty(),
                    "{w}x{h}: window_open should hide {ids:?}"
                );
            }
        });
    }
}
