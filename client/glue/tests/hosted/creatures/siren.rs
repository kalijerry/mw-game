//! 警报器接信号线：没拉拉杆不出声，拉下后有敌怪就提醒玩家，关掉后停。
use super::motion::summon;
use mw_net_glue::Stepper;
use crate::world;

#[test]
fn a_powered_siren_warns_the_player_of_an_enemy() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([2, 0, 0], "base:alarm_siren").unwrap();
    b.set([3, 0, 0], "base:signal_wire").unwrap();
    b.set([4, -1, 0], "base:stone").unwrap();
    b.set([4, 0, 0], "base:lever").unwrap();
    b.beats(40).unwrap();
    summon(b, "base:mob_wanderer", [6, 1, 0]);
    b.beats(40).unwrap();
    assert_eq!(alarms(b), 0, "没通电不出声");
    b.set([4, 0, 0], "base:lever_on").unwrap();
    b.beats_until("警报", 200, |b| alarms(b) > 0).unwrap();
    b.set([4, 0, 0], "base:lever").unwrap();
    b.beats(10).unwrap();
    let before = alarms(b);
    b.beats(40).unwrap();
    assert_eq!(alarms(b), before, "关掉后不再响");
}

/// 到现在为止收到过几次警报提示。
fn alarms(b: &Stepper) -> usize {
    b.net.told.iter().filter(|t| *t == "警报器响了").count()
}
