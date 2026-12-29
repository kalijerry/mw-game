//! `mw_ui::hud` 单元测试。

use super::*;
use mw_items::ItemId;

#[test]
fn held_fade_holds_for_2_5s_then_fades_out() {
    let mut f = HeldFade::default();
    let item = Some(ItemId(1));
    assert_eq!(f.step(0, item, 0.0, false), 1.0);
    assert_eq!(f.step(0, item, 2.4, false), 1.0);
    let mid = f.step(0, item, 0.21, false);
    assert!(mid > 0.0 && mid < 1.0, "expected fading alpha, got {mid}");
    assert_eq!(f.step(0, item, 0.5, false), 0.0);

    // Switching slot resets the hold timer.
    assert_eq!(f.step(1, item, 0.0, false), 1.0);
    // Reduced motion hides immediately after hold duration.
    assert_eq!(f.step(1, item, 2.51, true), 0.0);
    assert_eq!(f.step(2, None, 0.0, false), 0.0);
}

#[test]
fn empty_xp_bar_is_hidden_when_ratio_is_none() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let mut player = PlayerInv::new();
    player.sync(&items);
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut without_xp = DrawList::default();
    draw_with_state(
        &data,
        &player,
        (800.0, 600.0),
        true,
        None,
        1.0,
        false,
        &mut without_xp,
    );
    let mut with_xp = DrawList::default();
    draw_with_state(
        &data,
        &player,
        (800.0, 600.0),
        true,
        Some(0.5),
        1.0,
        false,
        &mut with_xp,
    );
    assert!(with_xp.cmds.len() > without_xp.cmds.len());
}

#[test]
fn selected_frame_never_covers_the_held_item() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let mut player = PlayerInv::new();
    player.sync(&items);
    player.inv.set(0, Some(ItemStack::new(ItemId(1), 1)));
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut out = DrawList::default();
    draw(&data, &player, (800.0, 600.0), true, &mut out);
    let frame = out
        .skins
        .iter()
        .find(|s| s.element.ends_with("_selected"))
        .expect("选中框");
    let item = out
        .cmds
        .iter()
        .position(|c| matches!(c, crate::draw::DrawCmd::Item { .. }))
        .expect("手持物图标");
    // 材质包的选中框中心可以不透明，必须画在图标之前。
    assert!(
        frame.end <= item,
        "frame {}..{} item {item}",
        frame.start,
        frame.end
    );
}

#[test]
fn dead_player_gets_no_crosshair() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let mut player = PlayerInv::new();
    player.sync(&items);
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let keys = |dead: bool| {
        let mut out = DrawList::default();
        draw_with_state(
            &data,
            &player,
            (800.0, 600.0),
            true,
            None,
            1.0,
            dead,
            &mut out,
        );
        out.skins.iter().map(|s| s.element).collect::<Vec<_>>()
    };
    assert!(keys(false).contains(&"crosshair"));
    assert!(!keys(true).contains(&"crosshair"));
}

#[test]
fn attack_cooldown_bar_shows_charging_and_hides_when_idle_or_ready() {
    let mut out = DrawList::default();
    assert!(draw_attack_cooldown(&mut out, (800.0, 600.0), None, false).is_none());
    assert!(draw_attack_cooldown(&mut out, (800.0, 600.0), Some(1.0), false).is_none());
    let charging = draw_attack_cooldown(&mut out, (800.0, 600.0), Some(0.5), false)
        .expect("charging bar should render");
    assert_eq!(charging.w, ATTACK_BAR_W);
    assert_eq!(charging.h, ATTACK_BAR_H);
    assert!(charging.y > 300.0);
    let flash = draw_attack_cooldown(&mut out, (800.0, 600.0), Some(1.0), true)
        .expect("full flash bar should render");
    assert_eq!(flash.w, ATTACK_BAR_W);
    assert!(out.skins.iter().any(|s| s.element == "bar_attack_bg"));
    assert!(out.skins.iter().any(|s| s.element == "bar_attack_fill"));
}
