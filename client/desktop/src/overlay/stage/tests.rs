//! `stage` 的测试。

use super::*;
use crate::overlay::goal::{draw_goal_card, LABEL_PAD};

fn entry(stage: &Stage, id: &str) -> Rect {
    from_layout(stage.entries().iter().find(|e| e.id == id).unwrap().rect)
}

fn base_info() -> HudInfo<'static> {
    HudInfo {
        pos: glam::DVec3::ZERO,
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
        notice: Some("已保存"),
        build: "t",
        present: "",
        frame_ms: 0.,
        gpu_ms: None,
        vitals: Some(mw_play::VitalsView {
            health: 20,
            max_health: 20,
            air_ms: 15_000,
            max_air_ms: 15_000,
            ..Default::default()
        }),
        hunger: Some(mw_play::HungerView {
            bar: 20,
            max: 20,
            saturation: 5_000,
            shaking: false,
            eating: 0.,
            intensity: mw_play::Intensity::Standard,
        }),
        hotbar: None,
        gui_scale: 1.,
        fps_line: Some("60 FPS".into()),
        fps: 60.,
        prompt_hint: Some("E 背包 · Q 丢弃 · 空格 跳跃 · Esc 菜单".into()),
        dash: Vec::new(),
        vehicle_hud: None,
        in_lava: false,
        hurt_flash: 0.,
        command_card_top: None,
        extra: Vec::new(),
        look: mw_ui::skin::Look::Dark,
        reduced_motion: false,
        xp_total: None,
        xp_level: 0,
        xp_ratio: 0.0,
        look_rect: None,
        touch_rects: Vec::new(),
        combat: None,
        toasts: Vec::new(),
        toast_queued: 0,
        frozen_badge: None,
        space_hud: None,
        phase_sec: 0.0,
        skin: None,
        pure_base: false,
        mainline: None,
        quest_goal: None,
        expedition: None,
        magic: None,
        bio: None,
        status_effects: Vec::new(),
        instruments: Default::default(),
    }
}

#[test]
fn status_text_dodges_a_wide_hotbar() {
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(400., 300.));
    let hotbar = Rect::from_min_size(Pos2::new(20., 250.), egui::vec2(360., 40.));
    let mut stage = Stage::new(to_layout(screen), 4.);
    stage.reserve("hotbar", Layer::Hud, to_layout(hotbar));
    let want = Rect::from_min_size(Pos2::new(12., 270.), egui::vec2(100., 18.));
    let got = place_up(&mut stage, "status", Layer::Info, want);
    assert!(!got.intersects(hotbar));
    assert_eq!(got.min.x, 12.);
}

#[test]
fn goal_and_trial_avoid_crosshair_minimap_and_hints_on_desktop_and_phone() {
    let ctx = egui::Context::default();
    let long_goal = "按住左键砍树。打开背包（按键见右下角）把原木合成木板，4 块木板做工作台，拿在手里右键摆下。右侧列表点物品能查配方。";
    let long_trial =
        "附加说明：场景已就绪。\n走向载具并空手右键核心驾驶，按键提示在屏幕下方，飞机在右侧跑道。";
    for (w, h) in [
        (1280., 800.),
        (960., 540.),
        (844., 390.),
        (800., 480.),
        (640., 360.),
    ] {
        for (title, body, ids, max_w) in [
            (
                "开局目标 1/10",
                long_goal,
                ("goal_title", "goal_body"),
                400.,
            ),
            (
                "试玩 · 载具",
                long_trial,
                ("trial_title", "trial_body"),
                360.,
            ),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(w, h));
            let raw = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run_ui(raw, |root| {
                let p = root
                    .ctx()
                    .layer_painter(egui::LayerId::new(egui::Order::Foreground, "test".into()));
                let info = base_info();
                let slot = mw_ui::hud::HOTBAR_SLOT;
                let hotbar = Rect::from_min_size(
                    Pos2::new(screen.center().x - 4.5 * slot, screen.bottom() - slot - 8.),
                    egui::vec2(9. * slot, slot),
                );
                let mut stage = hud_stage(screen, hotbar, &info);
                let side = super::super::map_draw::mini_side(h);
                let mini = Rect::from_min_size(
                    Pos2::new(screen.right() - side - 12., 12.),
                    egui::vec2(side, side),
                )
                .expand(3.);
                stage.reserve("minimap", Layer::Hud, to_layout(mini));
                let fps = Rect::from_min_size(Pos2::new(12., 12.), egui::vec2(60., 18.))
                    .expand2(LABEL_PAD);
                stage.reserve("fps", Layer::Hud, to_layout(fps));
                let pal = super::super::theme_bridge::HudPalette::for_look(info.look);
                let (title_r, body_r) =
                    draw_goal_card(&p, &mut stage, &pal, None, ids, title, body, max_w).unwrap();
                let hint = info.prompt_hint.as_deref().unwrap();
                let _ = placed(
                    &p,
                    &mut stage,
                    "prompt_hint",
                    Layer::Info,
                    Pos2::new(screen.right() - 12., screen.bottom() - 12.),
                    Align2::RIGHT_BOTTOM,
                    hint,
                    13.,
                );
                let notice = info.notice.unwrap();
                let _ = placed(
                    &p,
                    &mut stage,
                    "notice",
                    Layer::Toast,
                    Pos2::new(screen.center().x, screen.bottom() - 100.),
                    Align2::CENTER_BOTTOM,
                    notice,
                    17.,
                );
                let cross = entry(&stage, "crosshair");
                let hint_r = entry(&stage, "prompt_hint");
                let notice_r = entry(&stage, "notice");
                for (name, a, other, b) in [
                    (ids.0, title_r, "crosshair", cross),
                    (ids.1, body_r, "crosshair", cross),
                    (ids.0, title_r, "minimap", mini),
                    (ids.1, body_r, "minimap", mini),
                    (ids.0, title_r, "fps", fps),
                    (ids.0, title_r, ids.1, body_r),
                    ("prompt_hint", hint_r, ids.0, title_r),
                    ("prompt_hint", hint_r, ids.1, body_r),
                    ("prompt_hint", hint_r, "hotbar", hotbar),
                    ("prompt_hint", hint_r, "crosshair", cross),
                    ("notice", notice_r, ids.0, title_r),
                    ("notice", notice_r, ids.1, body_r),
                    ("notice", notice_r, "prompt_hint", hint_r),
                ] {
                    assert!(
                        !a.intersects(b),
                        "{w}x{h}: {name} {a:?} overlaps {other} {b:?}"
                    );
                }
            });
        }
    }
}
