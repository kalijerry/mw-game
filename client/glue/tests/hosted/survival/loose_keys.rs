//! Q 丢一件、Ctrl+Q 丢整组：照桌面端联机（含本地服务）时的调用，丢完服务端背包和地上要一致。
use crate::{view, world, World};
use mw_net_glue::Stepper;
use mw_play::Survival;

fn ground(b: &Stepper) -> u32 {
    let id = b.items.id("dirt").unwrap();
    let drops = b.game.loose_items().filter(|d| d.item == id.0);
    drops.map(|d| d.count).sum()
}

fn throw(b: &mut Stepper, whole: bool) -> bool {
    let mut s = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    b.game.throw_held(&mut s, whole)
}

#[test]
fn q_throws_one_and_ctrl_q_throws_the_whole_stack() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("dirt", 5).unwrap();
    assert!(throw(b, false), "Q 应丢出一件");
    b.beats(5).unwrap();
    // 让服务端下发一份新背包，盖掉本机的预测。
    b.command("/give stick 1".into(), |b| b.count("stick") == 1)
        .unwrap();
    b.beats(5).unwrap();
    assert_eq!((b.count("dirt"), ground(b)), (4, 1));
    assert!(throw(b, true), "Ctrl+Q 应丢出整组");
    b.beats(5).unwrap();
    b.command("/give stick 1".into(), |b| b.count("stick") == 2)
        .unwrap();
    b.beats(5).unwrap();
    assert_eq!((b.count("dirt"), ground(b)), (0, 5));
    assert!(!throw(b, false), "手里没东西什么也不丢");
}

#[test]
fn drops_on_the_ground_survive_a_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    b.hold("dirt", 7).unwrap();
    assert!(throw(&mut b, true));
    b.until("丢在地上", |b| ground(b) == 7).unwrap();
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("重开后还在地上", |b| ground(b) == 7).unwrap();
}
