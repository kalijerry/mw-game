//! 冻结/解冻与冻结期间存档、跨区域合并及旧版存档兼容/坏档拒读测试。
use super::{at_pos, build_airship_at, build_breached_boat_at, chunk_of_pos};
use crate::common::Yard;
use mw_fleet::{decode_note, Controls, Heading};
use mw_motion::Pose;
use mw_save::Writer;
use mw_world::from_i64;

#[test]
fn airship_and_breached_boat_survive_freeze_thaw_and_frozen_save() {
    let mut y = Yard::new();
    let key = build_airship_at(&mut y, 0);
    y.run(10.0);
    let hot_before = y.fleet.status(key).unwrap().heat;
    assert!(hot_before > 0.5);
    let cp = chunk_of_pos(y.fleet.pose(key).unwrap().at);
    let saved = y.world.remove_chunk(cp).unwrap();
    y.ms += 20;
    y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    assert!(y.fleet.status(key).is_none());
    y.fleet.write_notes_at(&mut y.spaces, y.ms, "base:main");
    let note = decode_note(y.spaces.get(key).unwrap().note())
        .unwrap()
        .unwrap();
    assert!((note.memory.heat - hot_before).abs() < 1e-4);
    y.world.insert_chunk(cp, saved);
    y.ms += 20;
    y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    assert!((y.fleet.status(key).unwrap().heat - hot_before).abs() < 0.02);

    let mut yb = Yard::new();
    let bkey = build_breached_boat_at(&mut yb, 0);
    let mut yctrl = Yard::new();
    let ckey = build_breached_boat_at(&mut yctrl, 0);
    assert!(yb.fleet.status(bkey).unwrap().telemetry.flood_mass > 1.0);
    let bcp = chunk_of_pos(yb.fleet.pose(bkey).unwrap().at);
    let bchunk = yb.world.remove_chunk(bcp).unwrap();
    yb.ms += 20;
    yb.fleet.step(&yb.world, &mut yb.spaces, &yb.catalog, yb.ms);
    assert!(yb.fleet.status(bkey).is_none());
    yb.fleet.write_notes_at(&mut yb.spaces, yb.ms, "base:main");
    let bnote = decode_note(yb.spaces.get(bkey).unwrap().note())
        .unwrap()
        .unwrap();
    assert!(!bnote.memory.breached.is_empty());
    yb.world.insert_chunk(bcp, bchunk);
    yb.ms += 20;
    yb.fleet.step(&yb.world, &mut yb.spaces, &yb.catalog, yb.ms);
    yctrl.ms = yb.ms;
    yctrl
        .fleet
        .step(&yctrl.world, &mut yctrl.spaces, &yctrl.catalog, yctrl.ms);
    let st_after = yb.fleet.status(bkey).unwrap();
    let st_ctrl = yctrl.fleet.status(ckey).unwrap();
    assert!(
        (st_after.telemetry.flood_mass - st_ctrl.telemetry.flood_mass).abs() < 0.5,
        "thaw flood {} vs ctrl {}",
        st_after.telemetry.flood_mass,
        st_ctrl.telemetry.flood_mass
    );
    assert!(
        (st_after.telemetry.displacement - st_ctrl.telemetry.displacement).abs() < 15.0,
        "thaw disp {} vs ctrl {}",
        st_after.telemetry.displacement,
        st_ctrl.telemetry.displacement
    );
}

#[test]
fn airship_and_breached_boat_survive_cross_region_merge() {
    // `HOME = 24_576`：在 24_560 放载具（0 号区域），再在 24_640 放锚点车（1 号区域）触发 rehome 合并。
    let mut y = Yard::at([from_i64(24_576).unwrap(), from_i64(0).unwrap()]);
    let akey = build_airship_at(&mut y, 24_560);
    y.run(10.0);
    let hot_before = y.fleet.status(akey).unwrap().heat;
    assert!(hot_before > 0.5);
    let _anchor = y.car(at_pos(24_640, 5, 0));
    y.launch(at_pos(24_640, 5, 0), Heading::North).unwrap();
    y.ms += 20;
    y.fleet.step(&y.world, &mut y.spaces, &y.catalog, y.ms);
    assert!((y.fleet.status(akey).unwrap().heat - hot_before).abs() < 0.02);

    let mut yb = Yard::at([from_i64(24_576).unwrap(), from_i64(0).unwrap()]);
    let bkey = build_breached_boat_at(&mut yb, 24_560);
    let mut yctrl = Yard::at([from_i64(24_576).unwrap(), from_i64(0).unwrap()]);
    let ckey = build_breached_boat_at(&mut yctrl, 24_560);
    assert!(yb.fleet.status(bkey).unwrap().telemetry.flood_mass > 1.0);
    let _anchor_b = yb.car(at_pos(24_640, 5, 0));
    yb.launch(at_pos(24_640, 5, 0), Heading::North).unwrap();
    yb.ms += 20;
    yctrl.ms += 20;
    yb.fleet.step(&yb.world, &mut yb.spaces, &yb.catalog, yb.ms);
    yctrl
        .fleet
        .step(&yctrl.world, &mut yctrl.spaces, &yctrl.catalog, yctrl.ms);
    let st_after = yb.fleet.status(bkey).unwrap();
    let st_ctrl = yctrl.fleet.status(ckey).unwrap();
    assert!(
        (st_after.telemetry.flood_mass - st_ctrl.telemetry.flood_mass).abs() < 0.01,
        "merge flood {} vs ctrl {}",
        st_after.telemetry.flood_mass,
        st_ctrl.telemetry.flood_mass
    );
    assert!(
        (st_after.telemetry.displacement - st_ctrl.telemetry.displacement).abs() < 0.05,
        "merge disp {} vs ctrl {}",
        st_after.telemetry.displacement,
        st_ctrl.telemetry.displacement
    );
}

#[test]
fn legacy_v2_defaults_and_corrupted_state_extension_rejected() {
    let mut y = Yard::new();
    let key = build_airship_at(&mut y, 0);
    y.run(1.0);
    y.fleet.write_notes_at(&mut y.spaces, y.ms, "base:main");
    let mut truncated = y.spaces.get(key).unwrap().note().to_vec();
    truncated.pop();
    assert!(decode_note(&truncated).is_err());

    let pose = Pose::REST;
    let mut v2 = Writer::new();
    v2.str("vehicle").u8(2).u8(Heading::North.code());
    for v in pose
        .at
        .iter()
        .chain(&pose.turn.0)
        .chain(&pose.velocity)
        .chain(&pose.spin)
    {
        v2.u64(v.to_bits());
    }
    v2.u64(500).str("base:main");
    let c = Controls::default();
    v2.u32(c.throttle.to_bits())
        .u32(c.steer.to_bits())
        .u32(c.lift.to_bits())
        .u8(u8::from(c.brake))
        .u8(u8::from(c.manned))
        .u32(0)
        .u32(0);
    let v2_prefix = v2.finish();
    let mut legacy = Writer::new();
    for b in &v2_prefix {
        legacy.u8(*b);
    }
    legacy.bytes(b"");
    let decoded = decode_note(&legacy.finish()).unwrap().unwrap();
    assert_eq!(decoded.memory.heat, 0.0);
    assert!(decoded.memory.breached.is_empty());

    // 构造非法 heat=2.0 的 mw:state\0 块，必须拒读。
    let mut bad_state_body = Writer::new();
    bad_state_body.u8(1).u32(2.0f32.to_bits()).u32(0);
    let body = bad_state_body.finish();
    let mut ext = Vec::from(&b"mw:state\0"[..]);
    ext.extend_from_slice(&(body.len() as u32).to_le_bytes());
    ext.extend_from_slice(&body);
    let mut bad = Writer::new();
    for b in &v2_prefix {
        bad.u8(*b);
    }
    bad.bytes(&ext);
    assert!(decode_note(&bad.finish()).is_err());
}
