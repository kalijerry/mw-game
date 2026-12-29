//! 冒险模式（`CanDestroy` / `CanPlaceOn`）与旁观模式交互拦截回归测试。
#![allow(missing_docs)]

mod basekit;

use basekit::terrain::STONE;
use basekit::{World, AHEAD, ME};
use mw_actions::Action;
use mw_mod_player::Mode;
use mw_runtime::action::Reject;

fn set_mode(w: &mut World, mode: Mode) {
    let mut core = w.players.core(ME).unwrap().clone();
    core.mode = mode;
    w.players.insert(ME, core, 0);
}

fn try_act(w: &mut World, action: Action) -> Result<(), Reject> {
    let req = w.request(ME, action);
    w.check(&req).map(|_| ())
}

#[test]
fn adventure_blocks_bare_hand_and_untagged_break_and_allows_can_destroy() {
    let mut w = World::new();
    w.put_block(AHEAD, STONE);
    set_mode(&mut w, Mode::Adventure);

    // 徒手挖石拒绝
    assert!(matches!(
        try_act(
            &mut w,
            Action::Break {
                pos: AHEAD,
                face: 1
            }
        ),
        Err(Reject::Invalid(_))
    ));

    // 无标签镐挖石拒绝
    let pick = w.stack("pick_stone", 1);
    let mut core = w.players.core(ME).unwrap().clone();
    core.survival.inv.set(0, Some(pick));
    w.players.insert(ME, core, 0);
    assert!(matches!(
        try_act(
            &mut w,
            Action::Break {
                pos: AHEAD,
                face: 1
            }
        ),
        Err(Reject::Invalid(_))
    ));

    // 仅带 CanDestroy(dirt) 不能挖 stone
    let wrong = w.reg.with_can_destroy(pick, &["dirt"]).unwrap();
    let mut core = w.players.core(ME).unwrap().clone();
    core.survival.inv.set(0, Some(wrong));
    w.players.insert(ME, core, 0);
    assert!(matches!(
        try_act(
            &mut w,
            Action::Break {
                pos: AHEAD,
                face: 1
            }
        ),
        Err(Reject::Invalid(_))
    ));

    // 带 CanDestroy(stone) 允许挖 stone
    let right = w.reg.with_can_destroy(pick, &["base:stone"]).unwrap();
    let mut core = w.players.core(ME).unwrap().clone();
    core.survival.inv.set(0, Some(right));
    w.players.insert(ME, core, 0);
    assert!(try_act(
        &mut w,
        Action::Break {
            pos: AHEAD,
            face: 1
        }
    )
    .is_ok());
}

#[test]
fn adventure_requires_can_place_on_and_spectator_forbids_mutations() {
    let mut w = World::new();
    w.put_block(AHEAD, STONE);
    set_mode(&mut w, Mode::Adventure);

    // 无标签方块不能放在石头上
    let block = w.stack("dirt", 2);
    let mut core = w.players.core(ME).unwrap().clone();
    core.survival.inv.set(0, Some(block));
    w.players.insert(ME, core, 0);
    let place = Action::UseBlock {
        pos: AHEAD,
        face: 5,
        hand: 0,
        look: 0,
    };
    assert!(matches!(
        try_act(&mut w, place.clone()),
        Err(Reject::Invalid(_))
    ));

    // 带 CanPlaceOn(stone) 允许放在石头上
    let tagged = w.reg.with_can_place_on(block, &["stone"]).unwrap();
    let mut core = w.players.core(ME).unwrap().clone();
    core.survival.inv.set(0, Some(tagged));
    w.players.insert(ME, core, 0);
    assert!(try_act(&mut w, place.clone()).is_ok());

    // 旁观模式拒绝一切拆放与拾取
    set_mode(&mut w, Mode::Spectator);
    assert!(matches!(
        try_act(
            &mut w,
            Action::Break {
                pos: AHEAD,
                face: 1
            }
        ),
        Err(Reject::Invalid(_))
    ));
    assert!(matches!(try_act(&mut w, place), Err(Reject::Invalid(_))));
}
