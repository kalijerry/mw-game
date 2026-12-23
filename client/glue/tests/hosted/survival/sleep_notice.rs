//! 夜里睡到天亮时告诉睡觉的人。
use super::life_campfire::aim_block;
use super::life_environment::{clock, say};
use crate::world;
use mw_play::TimeOfDay;

const BED: [i32; 3] = [2, 0, 0];

#[test]
fn sleeping_at_night_says_so() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set(BED, "base:bed").unwrap();
    say(b, "/weather clear");
    clock(b, "midnight", TimeOfDay::Midnight);
    aim_block(b, BED);
    b.click().unwrap();
    b.beats_until("睡醒的提示", 40, |b| {
        b.net.told.iter().any(|t| t.contains("已入睡至黎明"))
    })
    .unwrap();
}

#[test]
fn resting_by_a_campfire_does_not_claim_a_bed() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set(BED, "base:campfire").unwrap();
    say(b, "/weather clear");
    clock(b, "midnight", TimeOfDay::Midnight);
    aim_block(b, BED);
    b.click().unwrap();
    b.beats_until("烤火过夜的提示", 40, |b| {
        b.net.told.iter().any(|t| t.contains("靠着篝火"))
    })
    .unwrap();
    assert!(!b.net.told.iter().any(|t| t.contains("床铺")));
}
