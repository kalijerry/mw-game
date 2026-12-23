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
        &mut with_xp,
    );
    assert!(with_xp.cmds.len() > without_xp.cmds.len());
}
