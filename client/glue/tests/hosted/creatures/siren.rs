//! 警报器接信号线：拉下拉杆、附近有敌怪时，服务端提醒玩家。
use super::motion::summon;
use crate::world;

#[test]
fn a_powered_siren_warns_the_player_of_an_enemy() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([2, 0, 0], "base:alarm_siren").unwrap();
    b.set([3, 0, 0], "base:signal_wire").unwrap();
    b.set([4, -1, 0], "base:stone").unwrap();
    b.set([4, 0, 0], "base:lever_on").unwrap();
    b.beats(40).unwrap();
    summon(b, "base:mob_wanderer", [6, 1, 0]);
    b.beats_until("警报", 200, |b| {
        b.net.told.iter().any(|t| t == "警报器响了")
    })
    .unwrap();
}
