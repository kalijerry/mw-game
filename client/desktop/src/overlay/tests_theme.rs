//! S06 双主题同步、E4 死亡/联机模态卡片焦点交互、战斗 HUD 开关对比与堆叠 Toast 回归测试。

use super::hud::{HudInfo, ToastView};
use super::theme_bridge::HudPalette;
use super::{DeathAction, NetAction, NetBadgeKind, Overlay};
use egui::{Pos2, Rect};
use mw_play::{CombatHudView, EliteTargetView};
use mw_ui::skin::Look;
use mw_ui::NoticeLevel;

fn base_info(look: Look) -> HudInfo<'static> {
    HudInfo {
        command_card_top: None,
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
    let mut info = base_info(Look::Light);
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
        ..Default::default()
    });
    let active = ctx.run_ui(raw, |root| o.draw(root.ctx(), &info));
    assert!(active.shapes.len() > quiet.shapes.len());

    // 死亡页与联机断线弹窗焦点切换与确认。
    assert_eq!(o.confirm_death_focus(), DeathAction::Respawn);
    o.toggle_death_focus();
    assert_eq!(o.confirm_death_focus(), DeathAction::ReturnToTitle);

    o.key(winit::keyboard::KeyCode::ArrowRight, None, false, false);
    o.key(winit::keyboard::KeyCode::Enter, None, false, false);
    assert_eq!(o.take_net_action(), Some(NetAction::ReturnToTitle));
}

#[test]
fn hud_overlay_renders_default_pack_pixel_skins_without_callbacks_across_looks() {
    use egui::epaint::Primitive;
    use mw_uipaint::GuiSkin;
    use std::path::PathBuf;

    let ctx = egui::Context::default();
    let default = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");
    let skin = std::sync::Arc::new(GuiSkin::load(
        &ctx,
        std::slice::from_ref(&default),
        Some(&default),
    ));
    let o = Overlay::new(None);
    for look in [Look::Dark, Look::Light] {
        let mut info = base_info(look);
        info.skin = Some(skin.clone());
        info.vitals = Some(mw_play::VitalsView {
            health: 15,
            max_health: 20,
            armor: 12,
            air_ms: 9_500,
            max_air_ms: 15_000,
            burning: true,
            ..Default::default()
        });
        info.hunger = Some(mw_play::HungerView {
            bar: 13,
            max: 20,
            saturation: 2_000,
            shaking: false,
            eating: 0.4,
            intensity: mw_play::Intensity::Standard,
        });
        info.combat = Some(CombatHudView {
            hit_arc: Some((0.4, 0.7)),
            shield: Some((12, 20, true)),
            elite: Some(EliteTargetView {
                name: "精英卫士".into(),
                affixes: vec!["base:affix_sturdy".into()],
                hp: 25,
                max_hp: 40,
            }),
            ..Default::default()
        });
        info.toasts = vec![ToastView {
            text: "像素皮肤已启用".into(),
            level: NoticeLevel::Success,
            alpha: 1.0,
            offset_x: 0.0,
            count: 1,
        }];
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 720.0))),
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |root| o.draw(root.ctx(), &info));
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        let mut textured = 0usize;
        for cp in &prims {
            match &cp.primitive {
                Primitive::Mesh(m) => {
                    if m.texture_id != egui::TextureId::default() {
                        textured += 1;
                    }
                }
                Primitive::Callback(_) => panic!("HUD 像素皮肤禁止产出 Primitive::Callback"),
            }
        }
        assert!(
            textured >= 10,
            "look={look:?} 启用默认包皮肤后小地图/体征/战斗/Toast 应产出大量纹理 Mesh（实际 {textured}）"
        );
    }
}
