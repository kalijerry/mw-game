//! 白天用床：服务端认账后本机按“已睡下”提示重生点已绑定（原单机用例，#3351）。
use super::life_campfire::aim_block;
use super::life_environment::{clock, say};
use crate::world;
use mw_play::{Tell, TimeOfDay};
use mw_player::FrameInput;

#[test]
fn a_bed_used_by_day_is_acknowledged_as_slept() {
    let mut w = world(7);
    let b = &mut w.bench;
    let bed = [2, 0, 0];
    b.set(bed, "base:bed").unwrap();
    say(b, "/weather clear");
    clock(b, "noon", TimeOfDay::Noon);
    aim_block(b, bed);
    b.frame(FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    });
    // 桌面端按这一类结论弹出“重生点已绑定”。
    let sent = b.net.pending.iter().find(|(_, tell)| **tell == Tell::Slept);
    let key = *sent.expect("发出了睡觉命令").0;
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.remove(&key), Some(Ok(())));
}
