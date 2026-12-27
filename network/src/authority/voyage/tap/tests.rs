use super::super::super::life_tick_tests::{host, P, SPOT};
use super::*;
use mw_mod_diet::Intensity;
use std::sync::Arc;

fn player_with(items: &[&str]) -> AuthorityState {
    let mut st = host(Intensity::Standard, 20);
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    let rows: Vec<String> = [TAP, EMPTY_CELL, FULL_CELL]
        .iter()
        .map(|k| {
            format!(
                r#"{{"key":"{k}","name":"{k}","category":"material","max_stack":64,"color":1}}"#
            )
        })
        .collect();
    let rows = format!(r#"{{"items":[{}]}}"#, rows.join(","));
    catalog.append(&rows, r#"{"recipes":[]}"#).unwrap();
    let (all, recipes) = catalog.build().unwrap();
    st.players = crate::authority::players::Players::new(Arc::new(all), Arc::new(recipes));
    st.admit_player(P, None, SPOT, 0);
    for key in items {
        st.players.give(P, key, 1, 0).unwrap();
    }
    st
}

fn count(st: &AuthorityState, key: &str) -> u32 {
    let snap = st.players.snap(P, Some(SPOT));
    let id = snap.registry().id(key).unwrap();
    snap.core(P.0).unwrap().active().inv.count(id)
}

fn use_cluster(st: &mut AuthorityState, op: u64) -> bool {
    let who = (P, OpId(op), 0, mw_session::Digest(0));
    draw(st, who, [0, 0, 0].map(mw_coord::coord)).is_ok()
}

/// 带着汲能器和空电池才取得到电，取完簇要回满了才能再取。
#[test]
fn the_tap_charges_one_cell_and_then_the_cluster_must_recover() {
    let mut bare = player_with(&[EMPTY_CELL]);
    assert!(!use_cluster(&mut bare, 1), "没有汲能器");

    let mut st = player_with(&[TAP, EMPTY_CELL, EMPTY_CELL]);
    assert!(use_cluster(&mut st, 1));
    assert_eq!((count(&st, EMPTY_CELL), count(&st, FULL_CELL)), (1, 1));
    assert!(!use_cluster(&mut st, 2), "刚取空");
    assert_eq!((count(&st, EMPTY_CELL), count(&st, FULL_CELL)), (1, 1));
}
