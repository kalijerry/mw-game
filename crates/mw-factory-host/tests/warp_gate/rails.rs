//! 工地轨道：世界里铺满一圈后，一台吊机和一台冷源车轮流管四个方位，并生成轨道开动标记。

use super::*;
use mw_mod_endgame_site::rail_offsets;

#[test]
fn a_closed_track_lets_one_crane_and_one_chiller_cover_every_side() {
    let mut r = Rig::open(None);
    r.put(O, "warp_gate_core");
    r.put(CABLE, "cable_t4");
    r.source(5, 4_000);
    r.put(O.offset(aid_offset(Side::North)), "gate_crane");
    r.put(O.offset(chiller_offset(Side::North)), "gate_chiller");
    let track: Vec<_> = rail_offsets().map(|d| O.offset(d)).collect();
    assert_eq!(track.len(), 16);
    for &pos in &track[1..] {
        r.put(pos, "gate_rail");
    }
    r.flush(false);
    r.load_input("warp_sector_bearing_a", 4);
    r.run(60_000);
    // 差一格没连上：只有北边装得起来，且没有离位开动的工装。
    assert_eq!(passed(&r), 1);
    assert!(r.state.gate_tool_marks([O.x, O.y, O.z], 32).is_empty());
    r.put(track[0], "gate_rail");
    r.flush(false);
    r.run(300_000);
    assert_eq!(passed(&r), 4);
    assert!(r.state.gate_tool_marks([O.x, O.y, O.z], 32).is_empty());
}

#[test]
fn displaced_crane_and_chiller_report_smooth_game_time_travel_and_pause_without_power() {
    let mut r = Rig::open(None);
    r.put(O, "warp_gate_core");
    r.put(CABLE, "cable_t4");
    r.source(5, 4_000);
    r.put(O.offset(aid_offset(Side::North)), "gate_crane");
    r.put(O.offset(chiller_offset(Side::North)), "gate_chiller");
    for d in rail_offsets() {
        r.put(O.offset(d), "gate_rail");
    }
    r.flush(false);
    r.load_input("warp_sector_bearing_a", 2);
    // 前 30 秒北吊机在原位吊装，不产生离位标记。
    r.run(15_000);
    assert!(r.state.gate_tool_marks([O.x, O.y, O.z], 32).is_empty());
    r.run(15_000);
    // 第 30 秒北面开始试、东面借用北吊机开过去；按 400ms 步进确认帧间平滑推进。
    r.state.advance(400).unwrap();
    let mid = r.state.gate_tool_marks([O.x, O.y, O.z], 32);
    let [crane] = mid.as_slice() else {
        panic!("预期仅北吊机离位: {mid:?}");
    };
    assert!(!crane.chiller);
    assert_eq!((crane.home, crane.side), (Side::North, Side::East));
    assert_eq!((crane.travel_ms, crane.gone_ms), (10_000, 400));
    assert!(crane.moving && !crane.working);
    // 再走 2600ms，已走 3000ms，位于北东轨道之间。
    r.state.advance(2_600).unwrap();
    let [crane] = r.state.gate_tool_marks([O.x, O.y, O.z], 32)[..] else {
        panic!("预期北吊机仍在途中");
    };
    assert_eq!(crane.gone_ms, 3_000);
    assert!(crane.moving && !crane.working);
    // 停电后进度暂停在原处，不会按时间往前漂移。
    r.source(5, 0);
    r.state.advance(1_000).unwrap();
    let paused = r.state.gate_tool_marks([O.x, O.y, O.z], 32);
    let [crane] = paused.as_slice() else {
        panic!("断电后吊机应仍停在途中: {paused:?}");
    };
    let held_ms = crane.gone_ms;
    assert!(!crane.moving && !crane.working);
    r.state.advance(1_000).unwrap();
    let [still] = r.state.gate_tool_marks([O.x, O.y, O.z], 32)[..] else {
        panic!("断电期间吊机应保持原位");
    };
    assert_eq!(still.gone_ms, held_ms);
    assert!(!still.moving && !still.working);
    // 恢复供电后走完剩余路程，抵达东面并进入吊装作业态。
    r.source(5, 4_000);
    r.run(12_000);
    let arrived = r.state.gate_tool_marks([O.x, O.y, O.z], 32);
    let [crane] = arrived.as_slice() else {
        panic!("恢复供电后吊机应留在东面作业: {arrived:?}");
    };
    assert_eq!(crane.gone_ms, crane.travel_ms);
    assert!(!crane.moving && crane.working);
    // 等东面吊完转入单独试，冷源车也从北面沿轨道开往东面。
    r.run(32_000);
    let marks = r.state.gate_tool_marks([O.x, O.y, O.z], 32);
    assert!(
        marks
            .iter()
            .any(|m| m.chiller && m.home == Side::North && m.side == Side::East && m.gone_ms > 0),
        "预期冷源车沿轨道开往东面: {marks:?}"
    );
    // 超过查询半径时不返回。
    assert!(r
        .state
        .gate_tool_marks([O.x + 500, O.y, O.z], 32)
        .is_empty());
}

fn passed(r: &Rig) -> u32 {
    let reading = r.state.warp_gates.reading(O).unwrap();
    reading.ring.passed.count_ones()
}
