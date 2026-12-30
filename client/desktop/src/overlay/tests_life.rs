//! 生命相关的叠加界面测试：死亡记录、血条、饥饿条与熔岩遮罩。

use super::tests::{frame_with, rig};
use mw_play::{DamageSource, Death, VitalsView};

#[test]
fn deaths_keep_only_the_last_three_marks() {
    let (mut o, _g, _u) = rig();
    for i in 0..5 {
        o.on_death(&Death {
            at: glam::DVec3::new(f64::from(i), 70., 0.),
            source: DamageSource::Fall,
            relic: None,
        });
    }
    let names: Vec<_> = o.waypoints.list().iter().map(|w| w.name.clone()).collect();
    assert_eq!(names, ["死亡点 3", "死亡点 4", "死亡点 5"]);
    assert!(o.death_cause.as_deref().unwrap().contains("摔死"));
    o.on_respawn();
    assert!(o.death_cause.is_none());
}
#[test]
fn hearts_bubbles_and_death_screen_draw() {
    let (o, _g, _u) = rig();
    let ctx = egui::Context::default();
    let view = |health, air_ms, dead| VitalsView {
        health,
        max_health: 20,
        air_ms,
        max_air_ms: 15000,
        burning: false,
        dead,
        ..VitalsView::default()
    };
    let none = frame_with(&o, &ctx, None);
    let alive = frame_with(&o, &ctx, Some(view(13, 6000, false)));
    let dead = frame_with(&o, &ctx, Some(view(0, 0, true)));
    assert!(alive > none, "生存模式多画生命条和氧气条");
    assert!(dead > 0);
}
#[test]
fn hunger_bar_draws_more_than_none() {
    use mw_play::{HungerView, Intensity};
    let (o, _g, _u) = rig();
    let ctx = egui::Context::default();
    let v = VitalsView {
        health: 20,
        max_health: 20,
        air_ms: 15000,
        max_air_ms: 15000,
        burning: false,
        dead: false,
        ..VitalsView::default()
    };
    let h = HungerView {
        bar: 12,
        max: 20,
        saturation: 5_000,
        shaking: false,
        eating: 0.0,
        intensity: Intensity::Standard,
    };
    let without = super::tests::frame_with2(&o, &ctx, Some(v), None);
    let with = super::tests::frame_with2(&o, &ctx, Some(v), Some(h));
    assert!(with > without);

    let eating = HungerView { eating: 0.5, ..h };
    let with_eating = super::tests::frame_with2(&o, &ctx, Some(v), Some(eating));
    assert!(with_eating > with, "进食中应额外绘制进度条");
}
#[test]
fn lava_veil_draws_when_head_in_lava() {
    let (o, _g, _u) = rig();
    let ctx = egui::Context::default();
    let mut info = super::hud::HudInfo {
        pos: glam::DVec3::ZERO,
        biome: "",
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
        build: "",
        present: "",
        frame_ms: 0.,
        gpu_ms: None,
        vitals: None,
        hunger: None,
        hotbar: None,
        gui_scale: 1.,
        fps_line: None,
        fps: 0.,
        prompt_hint: None,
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
    };
    let count = |info: &super::hud::HudInfo| {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| o.draw(ui.ctx(), info));
        std::mem::take(&mut out.shapes).len()
    };
    let clear = count(&info);
    info.in_lava = true;
    assert!(count(&info) > clear, "熔岩遮罩应额外绘制全屏橙红层");
}

#[test]
fn death_chat_line_is_painted_above_the_death_veil() {
    let (mut o, _g, _u) = rig();
    o.on_death(&Death {
        at: glam::DVec3::new(1., 70., 2.),
        source: DamageSource::Fall,
        relic: None,
    });
    let ctx = egui::Context::default();
    let view = VitalsView {
        dead: true,
        ..VitalsView::default()
    };
    let shapes = super::tests::shapes_of(&o, &ctx, Some(view), None);
    // 死亡画面的暗角是唯一铺满整屏的网格。
    let veil = shapes.iter().rposition(
        |s| matches!(&s.shape, egui::Shape::Mesh(m) if m.calc_bounds() == ctx.content_rect()),
    );
    let line = shapes.iter().position(
        |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().contains("（1 70 2）")),
    );
    assert!(
        line.expect("死亡行在聊天栏") > veil.expect("暗角"),
        "暗角盖住了聊天栏"
    );
}

#[test]
fn death_hint_parsers_and_hardcore_death_flow() {
    use super::death_draw::{death_respawn_hint, parse_death_hints, DeathAction, DeathHintFlags};
    assert_eq!(
        parse_death_hints("摔死（遗物）"),
        DeathHintFlags { has_relic: true }
    );
    assert_eq!(
        parse_death_hints("Fall (Relic saved)"),
        DeathHintFlags { has_relic: true }
    );
    assert_eq!(
        parse_death_hints("摔死"),
        DeathHintFlags { has_relic: false }
    );
    assert_eq!(death_respawn_hint(Some(true)), "将在已绑定的床铺处重生");
    assert_eq!(
        death_respawn_hint(Some(false)),
        "将在世界出生点重生（床铺未绑定或已失效）"
    );
    assert_eq!(death_respawn_hint(None), "将在已绑定的床铺或世界出生点重生");

    let (mut o, _g, _u) = rig();
    o.on_death(&Death {
        at: glam::DVec3::new(0., 70., 0.),
        source: DamageSource::Fall,
        relic: None,
    });
    o.sync_mode_hud(crate::survival::Mode::Survival, true, 100, None);
    assert_eq!(o.confirm_death_focus(), DeathAction::Spectate);
    o.toggle_death_focus();
    assert_eq!(o.confirm_death_focus(), DeathAction::ReturnToTitle);

    let ctx = egui::Context::default();
    let hc_dead = VitalsView {
        dead: true,
        hardcore: true,
        ..VitalsView::default()
    };
    let _ = super::tests::shapes_of(&o, &ctx, Some(hc_dead), None);
    let shapes = super::tests::shapes_of(&o, &ctx, Some(hc_dead), None);
    let texts: Vec<_> = shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t.contains("旁观世界")),
        "极限死亡卡片应显示旁观世界按钮: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t.contains("立即重生")),
        "极限死亡卡片不应显示立即重生按钮: {texts:?}"
    );
}

#[test]
fn hardcore_hearts_and_spectator_status_pills_render() {
    let (o, _g, _u) = rig();
    o.sync_mode_hud(
        crate::survival::Mode::Spectator,
        true,
        150,
        Some("base:meadow_sheep".into()),
    );
    let ctx = egui::Context::default();
    let shapes = super::tests::shapes_of(&o, &ctx, None, None);
    let texts: Vec<_> = shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t.contains("旁观")), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("极限")), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("150%")), "{texts:?}");
    assert!(
        texts.iter().any(|t| t.contains("base:meadow_sheep")),
        "{texts:?}"
    );

    let (o2, _g, _u) = rig();
    let base_v = VitalsView {
        health: 20,
        max_health: 20,
        air_ms: 15_000,
        max_air_ms: 15_000,
        hardcore: false,
        ..VitalsView::default()
    };
    let hc_v = VitalsView {
        hardcore: true,
        ..base_v
    };
    let normal_count = frame_with(&o2, &ctx, Some(base_v));
    let hc_count = frame_with(&o2, &ctx, Some(hc_v));
    assert_ne!(
        normal_count, hc_count,
        "极限硬核心形点阵应区别于普通心形"
    );
}
