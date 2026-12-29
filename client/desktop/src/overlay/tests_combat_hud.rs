//! 战斗 HUD（护盾、波次、首领阶段）与幂等战斗通关结算浮层桌面测试。

use super::{HudInfo, Overlay};
use mw_play::{CombatHudView, CombatVictorySummary, EliteTargetView, TrialHudPhase};
use mw_ui::skin::Look;
use mw_ui::VictoryAction;

fn sample_info(look: Look) -> HudInfo<'static> {
    HudInfo {
        pos: glam::DVec3::ZERO,
        biome: "plains",
        yaw: 0.0,
        pitch: 0.0,
        creative: false,
        flying: false,
        sprinting: false,
        speed: 4.0,
        speed_scale: 1.0,
        cruise: None,
        loaded: 0,
        meshes: 0,
        notice: None,
        build: "test",
        present: "test",
        frame_ms: 16.0,
        gpu_ms: None,
        vitals: None,
        hunger: None,
        hotbar: None,
        gui_scale: 1.0,
        fps_line: None,
        fps: 60.0,
        prompt_hint: None,
        dash: Vec::new(),
        vehicle_hud: None,
        in_lava: false,
        command_card_top: None,
        hurt_flash: 0.0,
        extra: Vec::new(),
        look,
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
fn combat_hud_renders_shield_wave_boss_and_elite_across_looks() {
    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 720.0),
        )),
        ..Default::default()
    };
    let o = Overlay::new(None);

    let views = [
        CombatHudView {
            shield: Some((14, 20, true)),
            trial: Some(TrialHudPhase::Prep {
                remaining_ms: 2_500,
            }),
            ..Default::default()
        },
        CombatHudView {
            shield: Some((0, 20, false)),
            shield_needs_release: true,
            trial: Some(TrialHudPhase::Wave {
                index: 2,
                total: 3,
                remaining_ms: 12_000,
            }),
            ..Default::default()
        },
        CombatHudView {
            hit_arc: Some((0.6, 0.8)),
            shield: Some((8, 20, false)),
            shield_needs_release: false,
            elite: Some(EliteTargetView {
                name: "精英".into(),
                affixes: vec!["base:affix_sturdy".into()],
                hp: 20,
                max_hp: 40,
            }),
            trial: Some(TrialHudPhase::Boss {
                phase: 2,
                hp: 30,
                max_hp: 60,
                affixes: vec!["base:affix_guard".into()],
                enrage_remaining_ms: 42_000,
            }),
        },
    ];

    for look in [Look::Dark, Look::Light, Look::Classic] {
        let quiet = ctx.run_ui(raw.clone(), |root| o.draw(root.ctx(), &sample_info(look)));
        for view in &views {
            let mut info = sample_info(look);
            info.combat = Some(view.clone());
            let out = ctx.run_ui(raw.clone(), |root| o.draw(root.ctx(), &info));
            assert!(out.shapes.len() > quiet.shapes.len());
        }
    }
}

#[test]
fn combat_victory_overlay_is_idempotent_per_run_and_closes_on_continue() {
    let mut o = Overlay::new(None);
    let summary = CombatVictorySummary {
        run_id: 7,
        first_clear: true,
        cleared_at_ms: 88_000,
        kills: 15,
        reward_items: 17,
    };

    assert!(!o.combat_victory_open());
    assert!(o.open_combat_victory((1280.0, 720.0), summary.clone()));
    assert!(o.combat_victory_open());
    assert!(o.captures());
    assert_eq!(
        o.focus(false).owner(),
        Some((mw_hudlayout::Layer::Modal, "combat_victory"))
    );

    // 同一 run_id 重复触发不得再次弹窗。
    assert!(!o.open_combat_victory((1280.0, 720.0), summary.clone()));

    // Enter 确认默认焦点按钮（ContinuePlay）并关闭浮层。
    let enter = [egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }];
    o.feed_combat_victory_egui(&enter, 1.0, (1280.0, 720.0));
    assert_eq!(
        o.take_combat_victory_action(),
        Some(VictoryAction::ContinuePlay)
    );
    assert!(!o.combat_victory_open());
    assert!(!o.captures());

    // 关闭后同一 run_id 仍不再弹出。
    assert!(!o.open_combat_victory((1280.0, 720.0), summary));

    // 新场次 run_id 可以正常再次弹出。
    let next_run = CombatVictorySummary {
        run_id: 8,
        first_clear: false,
        cleared_at_ms: 140_000,
        kills: 24,
        reward_items: 9,
    };
    assert!(o.open_combat_victory((1280.0, 720.0), next_run));
    assert!(o.combat_victory_open());
}
