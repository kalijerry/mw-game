//! 世界时间与天气：改时刻、停走时不动模拟时钟，天气按种子推进并随存档恢复。
use super::{view, world, World};
use mw_net_glue::Stepper;
use mw_play::TimeOfDay;
use mw_world::environment::{Environment, WeatherRegistry, WEATHER_RAIN};

/// 发一行指令，等到服务端的回执，并要求成功。
pub(super) fn say(b: &mut Stepper, line: &str) {
    let n = b.net.replies.len();
    b.command(line.into(), |b| b.net.replies.len() > n).unwrap();
    let (ok, message) = &b.net.replies[n];
    assert!(*ok, "{line}: {message}");
}

/// 拨到某个时刻，等客户端看到。
pub(super) fn clock(b: &mut Stepper, name: &str, time: TimeOfDay) {
    say(b, &format!("/time set {name}"));
    b.until(name, |b| {
        let v = b.game.environment_view();
        v.phase_ms == time.phase_ms(v.day_length_ms)
    })
    .unwrap();
}

/// 走 `beats` 拍，等客户端的模拟时钟到 `sim_ms`。
fn advance(b: &mut Stepper, beats: usize, sim_ms: u64) {
    b.beats(beats).unwrap();
    b.until("时钟", |b| b.game.environment_view().sim_ms == sim_ms)
        .unwrap();
}

#[test]
fn time_set_and_freeze_do_not_change_sim_ms() {
    let mut w = world(2026);
    let b = &mut w.bench;
    clock(b, "noon", TimeOfDay::Noon);
    let before = b.game.environment_view().sim_ms;

    clock(b, "midnight", TimeOfDay::Midnight);
    assert_eq!(b.game.environment_view().sim_ms, before);
    assert!(b.game.environment_view().is_night);
    clock(b, "noon", TimeOfDay::Noon);
    assert_eq!(b.game.environment_view().sim_ms, before);
    assert!(!b.game.environment_view().is_night);

    let frozen = b.game.environment_view().phase_ms;
    say(b, "/time stop");
    advance(b, 2, before + 100);
    assert_eq!(b.game.environment_view().phase_ms, frozen);

    say(b, "/time start");
    advance(b, 2, before + 200);
    let v = b.game.environment_view();
    assert_eq!(v.phase_ms, (frozen + 100) % v.day_length_ms);
}

#[test]
fn weather_advances_deterministically_and_persists_across_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    clock(&mut b, "noon", TimeOfDay::Noon);
    let start = b.game.environment_view().sim_ms;
    b.beats(1200).unwrap();
    b.until("过了一分钟", |b| {
        b.game.environment_view().sim_ms == start + 60_000
    })
    .unwrap();
    let now = b.game.environment_view();
    let mut expected = Environment::new(now.day_length_ms).unwrap();
    expected.advance_to(now.sim_ms, 2026, &WeatherRegistry::new());
    assert_eq!(now.weather, expected.weather());

    // 手工切换为雨天并存档，验证重开后完整恢复。
    say(&mut b, "/weather rain");
    clock(&mut b, "sunset", TimeOfDay::Sunset);
    b.until("下雨", |b| {
        b.game.environment_view().weather == WEATHER_RAIN
    })
    .unwrap();
    let saved = b.game.environment_view();
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("时钟", |b| {
        b.game.environment_view().sim_ms == saved.sim_ms
    })
    .unwrap();
    let loaded = b.game.environment_view();
    assert_eq!(loaded.phase_ms, saved.phase_ms);
    assert_eq!(loaded.weather, WEATHER_RAIN);
    assert_eq!(loaded.sky_light_penalty, saved.sky_light_penalty);
    assert_eq!(loaded.precipitation, saved.precipitation);
}
