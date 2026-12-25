//! 底座主线 HUD、首领血条、通关结算与语义节点单元测试。

use super::*;
use crate::draw::{DrawList, UiRole};
use crate::input::{Button, Key, UiEvent};
use crate::skin::Look;
use crate::victory_overlay::VictoryAction;

#[test]
fn act_card_renders_all_four_acts_and_sanctum_status() {
    for act in 1..=4u8 {
        let view = MainlineHudView {
            act,
            sanctum_hint: if act == 3 {
                "NE 320m".into()
            } else {
                String::new()
            },
            pedestals_lit: if act >= 3 { 2 } else { 0 },
            victory: act == 4,
            ..MainlineHudView::default()
        };
        let mut out = DrawList::default();
        out.set_collect_semantics(true);
        let rect = draw_act_card(&mut out, (12.0, 12.0), 320.0, &view).expect("card drawn");
        assert!(rect.w <= 320.0 && rect.h > 40.0);
        let node = out
            .hints()
            .iter()
            .find(|h| h.id == "mainline_act")
            .expect("semantic act node");
        assert_eq!(node.role, UiRole::Label);
        assert_eq!(node.value.as_deref(), Some(format!("{act}/4").as_str()));
    }
}

#[test]
fn boss_bar_shows_shield_crystals_and_broken_state() {
    for alive in [4u8, 2, 0] {
        let view = MainlineHudView {
            act: 4,
            boss_active: true,
            boss_hp: 150,
            boss_max_hp: 200,
            crystals_alive: alive,
            ..MainlineHudView::default()
        };
        assert_eq!(view.boss_shielded(), alive > 0);
        let mut out = DrawList::default();
        out.set_collect_semantics(true);
        let rect = draw_boss_bar(&mut out, 480.0, 10.0, 360.0, &view).expect("boss bar");
        assert!(rect.w >= 160.0 && rect.h > 30.0);
        let boss = out
            .hints()
            .iter()
            .find(|h| h.id == "mainline_boss_bar")
            .expect("boss semantic node");
        assert_eq!(boss.role, UiRole::Progress);
        assert_eq!(boss.value.as_deref(), Some("150 / 200"));
        let crystals = out
            .hints()
            .iter()
            .find(|h| h.id == "mainline_crystals")
            .expect("crystals semantic node");
        assert_eq!(
            crystals.value.as_deref(),
            Some(format!("{alive}/4").as_str())
        );
    }
}

#[test]
fn victory_flow_opens_credits_returns_continues_and_exposes_semantics() {
    let mut flow = MainlineVictoryFlow::new((800.0, 600.0));
    flow.open_summary((800.0, 600.0), 125_000, 3, 1);
    assert!(flow.is_open());
    assert!(!flow.in_credits());
    assert_eq!(format_clear_time(125_000), "02:05");
    assert_eq!(format_clear_time(3_665_000), "1:01:05");

    let mut out = DrawList::default();
    out.set_collect_semantics(true);
    flow.draw(&mut out, false);
    let ids: Vec<&str> = out.hints().iter().map(|h| h.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "victory_dialog",
            "victory_credits",
            "victory_continue",
            "victory_return_title"
        ]
    );
    let credits_rect = out.hints()[1].rect;
    flow.event(&UiEvent::Move {
        x: credits_rect.x + credits_rect.w * 0.5,
        y: credits_rect.y + credits_rect.h * 0.5,
    });
    assert_eq!(
        flow.event(&UiEvent::Press {
            button: Button::Left,
            shift: false
        }),
        Some(VictoryAction::OpenCredits)
    );
    assert!(flow.in_credits());

    let mut credits_out = DrawList::default();
    credits_out.set_collect_semantics(true);
    flow.draw(&mut credits_out, false);
    let back = credits_out
        .hints()
        .iter()
        .find(|h| h.id == "credits_back")
        .expect("credits back semantic node");
    flow.event(&UiEvent::Move {
        x: back.rect.x + back.rect.w * 0.5,
        y: back.rect.y + back.rect.h * 0.5,
    });
    assert_eq!(
        flow.event(&UiEvent::Press {
            button: Button::Left,
            shift: false
        }),
        None
    );
    assert!(flow.is_open() && !flow.in_credits());

    assert_eq!(
        flow.event(&UiEvent::Key(Key::Escape)),
        Some(VictoryAction::ContinuePlay)
    );
    assert!(!flow.is_open());

    flow.open_summary((800.0, 600.0), 60_000, 0, 1);
    flow.event(&UiEvent::Key(Key::Right));
    assert_eq!(
        flow.event(&UiEvent::Key(Key::Enter)),
        Some(VictoryAction::ReturnTitle)
    );
    assert!(!flow.is_open());
    assert!(!flow.take_sounds().is_empty());
}

#[test]
fn mainline_semantics_stay_empty_when_disabled_and_fit_four_viewports() {
    let view = MainlineHudView {
        act: 4,
        boss_active: true,
        boss_hp: 90,
        boss_max_hp: 200,
        crystals_alive: 1,
        ..MainlineHudView::default()
    };
    for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
        for (w, h) in [
            (1280.0, 800.0),
            (960.0, 540.0),
            (844.0, 390.0),
            (640.0, 360.0),
        ] {
            let mut out = DrawList {
                look,
                ..DrawList::default()
            };
            let act_r = draw_act_card(&mut out, (12.0, 12.0), w * 0.35, &view).expect("act");
            let boss_r = draw_boss_bar(&mut out, w * 0.5, 10.0, w * 0.4, &view).expect("boss");
            assert!(act_r.right() <= w && act_r.bottom() <= h);
            assert!(boss_r.x >= 0.0 && boss_r.right() <= w && boss_r.bottom() <= h);
            assert!(out.hints().is_empty());
        }
    }
}
