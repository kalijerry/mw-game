//! 服务端爆炸对玩家的击退记录：覆盖近圈扣血、外圈无伤推力与创造免推。

use super::*;
use crate::authority::terrain::bulk::group;
use mw_mod_player::{Mode, PlayerCore, Pose};
use mw_mod_vitals::{DamageSource, VitalsRec};

fn corridor() -> Vec<([Coord; 3], BlockId)> {
    let mut put = Vec::new();
    for x in 9..=19 {
        for y in 7..=10 {
            for z in 7..=9 {
                put.push(([x, y, z], AIR));
            }
        }
    }
    put.push((BOMB, CHARGE));
    put
}

fn setup(feet: [f64; 3], mode: Mode) -> AuthorityState {
    let mut st = host(2, &corridor());
    st.admit_player(P, None, feet, 0);
    st.stand_for_test(P, feet);
    let cfg = st.life.vitals.state.config().clone();
    st.life.vitals.state.insert(P.0, VitalsRec::fresh(&cfg), 0);
    let mut core = PlayerCore::new(Pose {
        pos: feet,
        yaw: 0.0,
        pitch: 0.0,
    });
    core.mode = mode;
    st.players.state.insert(P.0, core, 0);
    st
}

#[test]
fn blast_records_knockback_for_near_damage_and_outer_ring_hits() {
    // 近圈（扣血 + 击退）：爆炸在 x=8，玩家在 x=11.5。
    let mut st = setup([11.5, 8.0, 8.5], Mode::Survival);
    let full = st.life.vitals.rec(P.0).unwrap().health();
    st.ignite_charges(P, &[BOMB], 50).unwrap();
    run(&mut st, 12);
    assert!(
        st.life.vitals.rec(P.0).unwrap().health() < full,
        "近圈应扣血"
    );
    let near: Vec<_> = st.life.vitals.recent_hurts(P.0).copied().collect();
    assert!(
        near.iter().any(|h| h.source == DamageSource::Explosion
            && h.amount > 0
            && h.knockback_mm_s[0] > 1_000),
        "近圈爆炸应记录正向 X 击退: {near:?}"
    );

    // 外圈（force 1..=12，damage == 0）：重摆炸药，玩家退到 8 格空气外（dx=8，force=6）。
    st.life.vitals.clear_hurts(P.0);
    st.land_bulk(&group(&[(BOMB, CHARGE)])).unwrap();
    st.stand_for_test(P, [16.5, 8.0, 8.5]);
    let before = st.life.vitals.rec(P.0).unwrap().health();
    st.ignite_charges(P, &[BOMB], 50).unwrap();
    run(&mut st, 15);
    assert_eq!(
        st.life.vitals.rec(P.0).unwrap().health(),
        before,
        "外圈冲击波不应扣血"
    );
    let outer: Vec<_> = st.life.vitals.recent_hurts(P.0).copied().collect();
    assert!(
        outer.iter().any(|h| h.source == DamageSource::Explosion
            && h.amount == 0
            && h.knockback_mm_s[0] > 0),
        "外圈无伤冲击波仍应记录正向 X 击退: {outer:?}"
    );
}

#[test]
fn creative_player_gets_no_outer_ring_blast_knockback() {
    let mut st = setup([16.5, 8.0, 8.5], Mode::Creative);
    let full = st.life.vitals.rec(P.0).unwrap().health();
    st.ignite_charges(P, &[BOMB], 50).unwrap();
    run(&mut st, 15);
    assert_eq!(st.life.vitals.rec(P.0).unwrap().health(), full);
    assert_eq!(st.life.vitals.recent_hurts(P.0).count(), 0);
}
