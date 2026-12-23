//! 睡觉：白天用床只绑定重生点；夜里或雷暴时跳到日出，不改模拟时钟。重生点由死后重生看出来。
use super::life_campfire::aim_block;
use super::life_environment::{clock, say};
use super::world;
use mw_net_glue::Stepper;
use mw_play::TimeOfDay;
use mw_world::environment::WEATHER_THUNDER;

const BED: [i32; 3] = [2, 0, 0];
const OTHER_BED: [i32; 3] = [-2, 0, 0];

fn use_bed(b: &mut Stepper, rel: [i32; 3]) {
    aim_block(b, rel);
    b.click().unwrap();
}

fn at_sunrise(b: &Stepper) -> bool {
    let v = b.game.environment_view();
    v.phase_ms == TimeOfDay::Sunrise.phase_ms(v.day_length_ms)
}

/// 死一次再重生，应落在 `rel` 那张床的床顶中心。
fn respawns_on(b: &mut Stepper, rel: [i32; 3]) {
    let bed = b.at(rel[0], rel[1], rel[2]);
    say(b, "/kill");
    b.until("死了", |b| b.game.vitals_view().dead).unwrap();
    assert!(b.game.request_remote_respawn());
    let (x, z) = (bed.x as f64 + 0.5, bed.z as f64 + 0.5);
    b.until("回到床上", |b| {
        let p = b.game.player().body.pos;
        !b.game.vitals_view().dead && (p.x - x).hypot(p.z - z) < 0.1
    })
    .unwrap();
    let y = b.game.player().body.pos.y;
    assert!((y - (bed.y as f64 + 1.0)).abs() < 0.6, "床顶: {y}");
}

#[test]
fn a_bed_used_by_day_binds_the_respawn_point_without_skipping() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set(BED, "base:bed").unwrap();
    say(b, "/weather clear");
    clock(b, "noon", TimeOfDay::Noon);
    let noon = b.game.environment_view().phase_ms;
    use_bed(b, BED);
    b.sync(b.at(BED[0], BED[1], BED[2])).unwrap();
    assert_eq!(b.game.environment_view().phase_ms, noon, "白天不跳夜");
    respawns_on(b, BED);
}

#[test]
fn sleeping_at_night_or_in_thunder_reaches_dawn() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set(BED, "base:bed").unwrap();
    b.set(OTHER_BED, "base:bed").unwrap();
    say(b, "/weather clear");
    clock(b, "midnight", TimeOfDay::Midnight);
    let sim = b.game.environment_view().sim_ms;
    use_bed(b, BED);
    b.until("跳到日出", |b| at_sunrise(b)).unwrap();
    assert_eq!(b.game.environment_view().sim_ms, sim, "睡觉不改权威时钟");
    b.beats(3).unwrap();
    let later = b.game.environment_view();
    assert!(later.phase_ms < later.day_length_ms / 2, "不会退回午夜");

    clock(b, "noon", TimeOfDay::Noon);
    say(b, "/weather thunder");
    b.until("雷暴", |b| {
        b.game.environment_view().weather == WEATHER_THUNDER
    })
    .unwrap();
    let sim = b.game.environment_view().sim_ms;
    use_bed(b, OTHER_BED);
    b.until("跳到日出", |b| at_sunrise(b)).unwrap();
    assert_eq!(b.game.environment_view().sim_ms, sim);
    respawns_on(b, OTHER_BED);
}
