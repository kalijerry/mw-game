//! 要在地上刻法阵的祭台仪式。储量上限与回复同 `altar.rs`：评分×100，每秒回复评分。

use mw_mod_magic::RiteAltar;
use mw_runtime::sites::supply_link::{Hastes, Pulses};
use mw_runtime::sites::world_link::WorldRequest;
use mw_runtime::sites::Site;

fn charged() -> RiteAltar {
    let mut a = RiteAltar::place(&[]).unwrap();
    // 评分 = 3×4 + min(9,6)×2 = 12 + 12 = 24：上限 2400，每秒 +24。
    a.edit("plants", &["3", "4", "9", "2"]).unwrap();
    a
}

/// 按给定的方块名答复挂着的法阵读请求；植物扫描那几条不答，储量上限保持不变。
fn answer(a: &mut RiteAltar, name: impl Fn([i32; 3]) -> &'static str) {
    for r in a.view().requests {
        let WorldRequest::Read { id, offsets } = r else {
            continue;
        };
        if !offsets
            .iter()
            .all(|&o| [3.0, 5.0, 7.0].iter().any(|&r| on_ring(o, r)))
        {
            continue;
        }
        let mut words = vec![id.to_string()];
        words.extend(offsets.iter().map(|&o| name(o).to_owned()));
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        a.edit("world", &words).unwrap();
    }
}

/// 把剩下的植物扫描按“读不到”答掉，站点才会发起下一轮。
fn blind_plants(a: &mut RiteAltar) {
    for r in a.view().requests {
        if let WorldRequest::Read { id, offsets } = r {
            let mut words = vec![id.to_string()];
            words.extend(offsets.iter().map(|_| "?".to_owned()));
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            a.edit("world", &words).unwrap();
        }
    }
}

/// 半径 `r` 的一圈刻线：到中心的距离四舍五入等于 `r`。
fn on_ring([x, y, z]: [i32; 3], r: f64) -> bool {
    y == 0 && f64::from(x * x + z * z).sqrt().round() == r
}

#[test]
fn rituals_need_the_circle_laid_on_the_ground() {
    let mut a = charged();
    a.advance(0, 100_000, 0); // 满储量 2400
    a.edit("offer", &["base:herb_bundle", "4"]).unwrap();
    assert_eq!(a.view().circle, 0);
    assert!(a.edit("grow", &[]).is_err());
    assert_eq!(a.view().cur, 2400);

    answer(&mut a, |o| {
        if on_ring(o, 3.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    assert_eq!(a.view().circle, 3);
    // 三阶仪式在一阶法阵里做不了。
    assert!(a.edit("echo", &[]).is_err());
    a.edit("grow", &[]).unwrap();
    assert_eq!(a.view().cur, 900);
}

#[test]
fn a_broken_circle_is_forgotten_but_an_unloaded_one_is_kept() {
    let mut a = charged();
    a.advance(0, 1000, 0);
    answer(&mut a, |o| {
        if on_ring(o, 5.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    assert_eq!(a.view().circle, 5);
    blind_plants(&mut a);
    a.advance(1000, 10_000, 0);
    answer(&mut a, |_| "?");
    assert_eq!(a.view().circle, 5);
    blind_plants(&mut a);
    a.advance(10_000, 20_000, 0);
    answer(&mut a, |_| "base:air");
    assert_eq!(a.view().circle, 0);
}

#[test]
fn field_echo_restores_a_quarter_then_cools_down() {
    let mut a = charged();
    a.advance(0, 1000, 0); // 储量 24
    answer(&mut a, |o| {
        if on_ring(o, 7.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    let before = a.view().cur;
    a.edit("offer", &["base:herb_bundle", "4"]).unwrap();
    a.edit("echo", &[]).unwrap();
    assert_eq!(a.view().cur, before + 600);
    assert_eq!(a.view().offerings.get("base:herb_bundle"), Some(&2));
    assert!(a.edit("echo", &[]).is_err());
    let back = RiteAltar::decode(&a.encode()).unwrap();
    assert_eq!(back, a);
    a.advance(1000, 1_801_000, 0);
    assert_eq!(a.view().echo_wait_ms, 0);
    a.edit("echo", &[]).unwrap();
}

#[test]
fn calm_lasts_ten_minutes_around_the_altar() {
    let mut a = charged();
    a.advance(0, 100_000, 0); // 满储量 2400
    a.edit("offer", &["base:herb_bundle", "2"]).unwrap();
    assert!(a.edit("calm", &[]).is_err(), "没有法阵");
    answer(&mut a, |o| {
        if on_ring(o, 3.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    a.edit("calm", &[]).unwrap();
    let v = a.view();
    assert_eq!((v.cur, v.calm_left_ms, v.calm_radius), (1400, 600_000, 24));
    assert!(a.edit("calm", &[]).is_err(), "生效中不能重做");
    assert_eq!(RiteAltar::decode(&a.encode()).unwrap(), a);
    assert!(a.advance(100_000, 700_000, 0));
    assert_eq!(a.view().calm_left_ms, 0);
}

#[test]
fn irrigation_keeps_twice_the_circle_wet_for_ten_minutes() {
    let mut a = charged();
    a.advance(0, 100_000, 0);
    a.edit("offer", &["base:herb_bundle", "1"]).unwrap();
    assert!(a.edit("irrigate", &[]).is_err(), "没有法阵");
    answer(&mut a, |o| {
        if on_ring(o, 3.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    a.edit("irrigate", &[]).unwrap();
    let v = a.view();
    assert_eq!((v.cur, v.wet_left_ms, v.wet_radius), (1900, 600_000, 6));
    assert_eq!(RiteAltar::decode(&a.encode()).unwrap(), a);
    assert!(a.advance(100_000, 700_000, 0));
    assert_eq!(a.view().wet_left_ms, 0);
}

#[test]
fn refill_needs_the_second_circle_and_is_sent_once() {
    let mut a = charged();
    a.advance(0, 100_000, 0);
    a.edit("offer", &["base:herb_bundle", "2"]).unwrap();
    answer(&mut a, |o| {
        if on_ring(o, 5.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    a.edit("refill", &[]).unwrap();
    let pulse = a.view().pulse().unwrap();
    assert_eq!((pulse.op, pulse.args.as_str()), ("refill", "10"));
    assert_eq!(RiteAltar::decode(&a.encode()).unwrap(), a);
    a.edit("pulsed", &[]).unwrap();
    assert_eq!(a.view().pulse(), None);
}

#[test]
fn harvest_bounty_needs_the_outer_circle_and_runs_out() {
    let mut a = charged();
    a.advance(0, 100_000, 0);
    a.edit("offer", &["base:herb_bundle", "3"]).unwrap();
    answer(&mut a, |o| {
        if on_ring(o, 7.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    assert!(a.edit("harvest", &[]).is_err(), "储量上限 2400 不够 2500");
    let mut b = charged();
    b.edit("plants", &["6", "4", "9", "6", "6", "2"]).unwrap();
    b.advance(0, 1_000_000, 0);
    b.edit("offer", &["base:herb_bundle", "3"]).unwrap();
    answer(&mut b, |o| {
        if on_ring(o, 7.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    b.edit("harvest", &[]).unwrap();
    assert_eq!(b.view().bounty_radius, 14);
    assert_eq!(RiteAltar::decode(&b.encode()).unwrap(), b);
    b.advance(1_000_000, 1_600_000, 0);
    assert_eq!(b.view().bounty_left_ms, 0);
}

#[test]
fn tempo_hastes_around_the_altar_for_a_minute() {
    let mut a = charged();
    a.edit("plants", &["6", "4", "9", "6"]).unwrap();
    a.advance(0, 1_000_000, 0);
    a.edit("offer", &["base:herb_bundle", "2"]).unwrap();
    answer(&mut a, |o| {
        if on_ring(o, 5.0) {
            "base:ritual_circle_mark"
        } else {
            "base:air"
        }
    });
    a.edit("tempo", &[]).unwrap();
    let h = a.view().haste().unwrap();
    assert_eq!((h.radius, h.pct, h.left_ms), (10, 10, 60_000));
    assert_eq!(RiteAltar::decode(&a.encode()).unwrap(), a);
    a.advance(1_000_000, 1_060_000, 0);
    assert_eq!(a.view().haste(), None);
}
