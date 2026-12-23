//! S06 验收回归测试：4 组视口全元素 `Stage` 零重叠、双主题同步、模态卡片、战斗 HUD 与堆叠 Toast。

use super::combat_draw::draw_combat;
use super::hud::{HudInfo, ToastView};
use super::probe_panel::probe_rect;
use super::stage::{from_layout, reserve_look_card, reserve_touch, to_layout};
use super::theme_bridge::HudPalette;
use super::{NetBadgeKind, Overlay};
use egui::{LayerId, Order, Pos2, Rect};
use mw_hudlayout::{Layer, Shift};
use mw_play::{CombatHudView, EliteTargetView};
use mw_ui::skin::Look;
use mw_ui::NoticeLevel;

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
            let info = empty_info(Look::Dark);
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
            // 精英血条（避让 look_card）
            draw_combat(&p, &mut stage, &pal, Some(&combat), false);
            // 探针面板（动态锚定，不重叠右上仪表组）
            let probe = probe_rect(&mut stage, 140.0, 320.0);
            assert!(
                probe.left() >= 0.0 && probe.right() <= w + 0.5 && probe.bottom() <= h + 0.5,
                "{w}x{h}: probe out of bounds: {probe:?}"
            );
            // 模拟 peek、speed_dial、status、notice
            let peek_want = Rect::from_min_size(
                Pos2::new(screen.center().x - 80.0, 12.0),
                egui::vec2(160.0, 38.0),
            );
            let _ = stage.place("peek", Layer::Info, to_layout(peek_want), Shift::Down);
            let dial_want = Rect::from_center_size(
                Pos2::new(screen.center().x, screen.center().y + 92.0),
                egui::vec2(260.0, 96.0),
            );
            let _ = stage.place("speed_dial", Layer::Info, to_layout(dial_want), Shift::Down);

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
            // 验证关键浮层两两不重叠（含 look_card vs elite_bar vs peek、probe vs minimap/clock/badge）。
            let by_id = |id: &str| {
                stage
                    .entries()
                    .iter()
                    .find(|e| e.id == id)
                    .map(|e| from_layout(e.rect))
            };
            for (a, b) in [
                ("look_card", "elite_bar"),
                ("look_card", "peek"),
                ("elite_bar", "peek"),
                ("probe_panel", "minimap"),
                ("probe_panel", "clock"),
                ("probe_panel", "net_badge"),
                ("crosshair", "hotbar"),
            ] {
                if let (Some(ra), Some(rb)) = (by_id(a), by_id(b)) {
                    assert!(
                        !ra.intersects(rb),
                        "{w}x{h}: {a} {ra:?} overlaps {b} {rb:?}"
                    );
                }
            }
        });
    }
}

#[test]
fn dark_and_light_palettes_and_modals_and_combat_hud_render_cleanly() {
    let dark = HudPalette::for_look(Look::Dark);
    let light = HudPalette::for_look(Look::Light);
    assert_ne!(dark.surface_hud, light.surface_hud);
    assert_ne!(dark.text_primary, light.text_primary);
    assert!(!dark.is_light && light.is_light);

    let mut o = Overlay::new(None);
    o.set_net_status(
        NetBadgeKind::Disconnected,
        "已断开".into(),
        Some("超时".into()),
        true,
    );
    o.death_cause = Some("摔死（遗物）".into());
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let mut info = empty_info(Look::Light);
    info.toasts = vec![
        ToastView {
            text: "信息".into(),
            level: NoticeLevel::Info,
            alpha: 1.0,
            offset_x: 0.0,
            count: 1,
        },
        ToastView {
            text: "成功".into(),
            level: NoticeLevel::Success,
            alpha: 1.0,
            offset_x: 0.0,
            count: 1,
        },
        ToastView {
            text: "警告".into(),
            level: NoticeLevel::Warning,
            alpha: 1.0,
            offset_x: 0.0,
            count: 2,
        },
    ];
    info.toast_queued = 2;
    info.frozen_badge = Some("时间已暂停");
    let raw = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let quiet = ctx.run_ui(raw.clone(), |root| o.draw(root.ctx(), &info));
    assert!(!quiet.shapes.is_empty());

    // 战斗 HUD 开启时产出额外图元。
    info.combat = Some(CombatHudView {
        hit_arc: Some((0.5, 0.8)),
        shield: Some((10, 20, true)),
        elite: Some(EliteTargetView {
            name: "精英".into(),
            affixes: vec!["base:affix_heavy".into()],
            hp: 10,
            max_hp: 20,
        }),
    });
    let active = ctx.run_ui(raw, |root| o.draw(root.ctx(), &info));
    assert!(active.shapes.len() > quiet.shapes.len());

    // 死亡页与联机断线弹窗焦点切换与确认。
    assert_eq!(o.confirm_death_focus(), super::DeathAction::Respawn);
    o.toggle_death_focus();
    assert_eq!(o.confirm_death_focus(), super::DeathAction::ReturnToTitle);

    o.key(winit::keyboard::KeyCode::ArrowRight, None, false, false);
    o.key(winit::keyboard::KeyCode::Enter, None, false, false);
    assert_eq!(o.take_net_action(), Some(super::NetAction::ReturnToTitle));
}
