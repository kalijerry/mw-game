//! 创造模式不受伤、不掉饱腹，切回生存照常受伤（原单机用例，#3351）。
use super::hunger::{catch_up, make_hungry};
use crate::{creative, world};
use mw_play::Mode;

#[test]
fn creative_mode_blocks_damage_and_hunger_loss() {
    let mut w = world(2026);
    let b = &mut w.bench;
    make_hungry(b);
    assert!(b.game.hunger_view().bar < b.game.hunger_view().max);
    creative(b);
    b.set([0, 1, 0], "base:stone").unwrap();
    b.beats(100).unwrap();
    catch_up(b);
    let v = b.game.vitals_view();
    assert_eq!(v.health, v.max_health, "创造模式免伤");
    let h = b.game.hunger_view();
    assert_eq!(h.bar, h.max);

    b.command("/gamemode survival".into(), |_| true).unwrap();
    b.mode = Mode::Survival;
    b.beats(100).unwrap();
    catch_up(b);
    let v = b.game.vitals_view();
    assert!(v.health < v.max_health, "切回生存照常受伤");
}
