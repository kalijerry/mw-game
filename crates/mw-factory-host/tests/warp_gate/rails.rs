//! 工地轨道：世界里铺满一圈后，一台吊机和一台冷源车轮流管四个方位。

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
    // 差一格没连上：只有北边装得起来。
    assert_eq!(passed(&r), 1);
    r.put(track[0], "gate_rail");
    r.flush(false);
    r.run(300_000);
    assert_eq!(passed(&r), 4);
}

fn passed(r: &Rig) -> u32 {
    let reading = r.state.warp_gates.reading(O).unwrap();
    reading.ring.passed.count_ones()
}
