//! 死亡与重生：背包进遗物箱且只办一次，死着不能走，创造不放箱，掉进虚空致死。
use super::life_environment::say;
use crate::{creative, world};
use mw_net_glue::Stepper;
use mw_play::DamageSource;
use mw_world::{BlockPos, BlockRegistry};

/// `/kill` 并等到死亡通知，返回死因和遗物箱位置。
fn kill(b: &mut Stepper) -> (DamageSource, Option<BlockPos>) {
    say(b, "/kill");
    b.until("死亡通知", |b| {
        b.net.died.is_some() && b.game.vitals_view().dead
    })
    .unwrap();
    b.net.died.take().unwrap()
}

/// 遗物箱里的东西，按物品编号排好。
fn contents(b: &mut Stepper, at: BlockPos) -> Vec<(u32, u32)> {
    b.sync(at).unwrap();
    let data = b.chest(at).unwrap().expect("遗物箱有内容");
    b.game.install_remote_chest(at, &data).unwrap();
    let chest = b.game.chest_at(at).expect("箱子");
    let slots = chest.read().unwrap();
    let mut all: Vec<_> = slots
        .slots()
        .iter()
        .flatten()
        .map(|s| (s.item.0, s.count))
        .collect();
    all.sort_unstable();
    all
}

#[test]
fn death_places_exactly_one_relic_with_exact_contents_and_repeats_are_noops() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.hold("stone", 40).unwrap();
    b.hold("berry", 5).unwrap();
    let item = |b: &Stepper, key: &str| b.items.id(key).expect(key).0;
    let mut want = vec![(item(b, "stone"), 40), (item(b, "berry"), 5)];
    want.sort_unstable();

    let (source, relic) = kill(b);
    assert_eq!(source, DamageSource::Command);
    let relic = relic.expect("放了遗物箱");
    b.until("背包已清空", |b| {
        b.count("stone") == 0 && b.count("berry") == 0
    })
    .unwrap();
    b.sync(relic).unwrap();
    let registry = |name: &str| b.game.registry().lookup(name);
    let chest = registry("base:chest_iron").or_else(|| registry("base:chest"));
    assert_eq!(b.game.block(relic), chest);
    assert_eq!(contents(b, relic), want, "40 石头与 5 浆果原样入箱");

    // 死着不能再死一次，也不能走动。
    let n = b.net.replies.len();
    b.command("/kill".into(), |b| b.net.replies.len() > n)
        .unwrap();
    assert!(!b.net.replies[n].0, "已经死了");
    let before = b.game.player().body.pos;
    b.walk(4);
    let now = b.game.player().body.pos;
    assert!((now.x - before.x).hypot(now.z - before.z) < 0.05);
    b.beats(30).unwrap();
    assert!(b.net.died.is_none());
    assert_eq!(contents(b, relic), want);

    assert!(b.game.request_remote_respawn());
    b.until("重生满血", |b| {
        let v = b.game.vitals_view();
        !v.dead && v.health == v.max_health
    })
    .unwrap();
    assert!(!b.game.request_remote_respawn(), "没死时重生无效");
    b.hold("stone", 3).unwrap();
    let (_, second) = kill(b);
    let second = second.expect("新死亡放新箱");
    assert_ne!(second, relic);
}

#[test]
fn creative_death_places_no_relic_and_keeps_the_bag() {
    let mut w = world(7);
    let b = &mut w.bench;
    creative(b);
    b.hold("stone", 40).unwrap();
    let (_, relic) = kill(b);
    assert!(relic.is_none(), "命令致死在创造里仍生效，但不放箱");
    b.beats(5).unwrap();
    assert_eq!(b.count("stone"), 40);
}
