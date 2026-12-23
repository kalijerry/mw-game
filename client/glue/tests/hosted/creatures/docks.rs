//! 停靠点随熔星炉控制器出现；没成形时生存身份去不了，创造身份可以。
use crate::{creative, world};
use mw_net_glue::Stepper;
use mw_world::BlockPos;

/// 发一行指令，返回它的回执。先走几拍，免得之前指令的回执晚到。
fn reply(b: &mut Stepper, line: &str) -> (bool, String) {
    b.beats(10).unwrap();
    let seen = b.net.replies.len();
    b.command(line.into(), |b| b.net.replies.len() > seen)
        .unwrap();
    b.net.replies[seen].clone()
}

/// 清单里以 `head` 开头的那一项所在的格。
fn listed_cell(message: &str, head: &str) -> [i64; 3] {
    let (_, rest) = message.split_once(head).expect(message);
    let (cell, _) = rest.split_once('，').expect("标着未通电");
    let v: Vec<i64> = cell
        .split_whitespace()
        .map(|n| n.parse().unwrap())
        .collect();
    v.try_into().unwrap()
}

#[test]
fn an_unfinished_forge_lists_its_dock_but_only_creative_may_travel() {
    let mut w = world(2026);
    let b = &mut w.bench;
    assert_eq!(reply(b, "/dock"), (true, "没有停靠点。".to_owned()));
    let at: BlockPos = b.at(0, 12, 0);
    b.set([0, 12, 0], "base:star_forge_core_controller")
        .unwrap();

    let (ok, list) = reply(b, "/dock");
    assert!(ok, "{list}");
    assert!(!list.contains("3. "), "只有两处停靠点：{list}");
    let platform = listed_cell(&list, "1. 地面平台（");
    let bridge = listed_cell(&list, "2. 登环桥（");
    // 蓝图偏移按朝向旋转，水平距离与高度差不变。
    for (cell, flat, up) in [(platform, 49, 0), (bridge, 961, 42)] {
        let dx = cell[0] - i64::from(at.x);
        let dz = cell[2] - i64::from(at.z);
        assert_eq!(dx * dx + dz * dz, flat, "{list}");
        assert_eq!(cell[1] - i64::from(at.y), up, "{list}");
    }

    let across = |b: &Stepper| {
        let p = b.game.player().body.pos;
        [p.x, p.z]
    };
    let before = across(b);
    let (ok, message) = reply(b, "/dock 1");
    assert!(!ok, "没通电时生存身份去不了：{message}");
    b.beats(5).unwrap();
    assert_eq!(across(b), before);

    creative(b);
    let (ok, message) = reply(b, "/dock 1");
    assert!(ok, "{message}");
    let target = [platform[0] as f64 + 0.5, platform[2] as f64 + 0.5];
    b.until("到停靠点", |b| {
        let p = across(b);
        (p[0] - target[0]).abs() < 0.1 && (p[1] - target[1]).abs() < 0.1
    })
    .unwrap();
}
