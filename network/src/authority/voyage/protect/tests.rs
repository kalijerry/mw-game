use super::super::super::life_tick_tests::{host, P, SPOT};
use super::*;
use crate::authority::hash_ticket;
use mw_mod_diet::Intensity;
use mw_runtime::{ModuleSet, WorldConfig};
use std::sync::Arc;

/// 站在 `dim` 里的玩家，背包里是 `items`。
fn out_there(dim: &str, items: &[&str]) -> AuthorityState {
    let mut st = host(Intensity::Standard, 20);
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    let rows: Vec<String> = [
        protect::CORE,
        protect::INSULATION,
        protect::SEAL,
        protect::RECHARGE,
    ]
    .iter()
    .map(|k| {
        format!(r#"{{"key":"{k}","name":"{k}","category":"material","max_stack":64,"color":1}}"#)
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
    let id = DimensionId::parse(dim).unwrap();
    let world = ModuleSet::new().build(WorldConfig::default()).unwrap();
    st.add_extra_dim_for_test(id.clone(), world, Default::default());
    st.route.dims.declare(id.clone());
    st.route.dims.switch(P, id.clone()).unwrap();
    st.players.change_dimension(P, id.as_str(), Some(SPOT));
    let ticket = hash_ticket(&[P.0 as u8; 32]);
    st.grants
        .grant(ticket, P, 1, mw_world::ChunkPos::new(0, 0, 0))
        .unwrap();
    st.stand_for_test(P, SPOT);
    st
}

fn spend(st: &mut AuthorityState, secs: u64) {
    for _ in 0..secs {
        st.tick_protection(P, 1000, 0).unwrap();
    }
}

#[test]
fn an_unprotected_player_is_sent_home_when_the_quota_runs_out() {
    let mut st = out_there("base:near", &[]);
    spend(&mut st, 199);
    assert_eq!(st.story.voyage.gauges[&P.0].units(), 3);
    spend(&mut st, 1);
    assert!(st.route.dims.current(P).dim.is_main());
    assert!(!st.story.voyage.gauges.contains_key(&P.0));
}

#[test]
fn a_full_suit_lasts_and_a_recharge_pack_is_used_when_low() {
    let worn = [
        "suit_core",
        "suit_insulation",
        "suit_seal",
        "suit_recharge_pack",
    ];
    let mut st = out_there("base:near", &worn);
    spend(&mut st, 451);
    // 满额 600、每秒 1：掉到 150 以下时用掉唯一的补给包，补 300。
    assert_eq!(st.story.voyage.gauges[&P.0].units(), 449);
    spend(&mut st, 448);
    assert!(!st.route.dims.current(P).dim.is_main());
    spend(&mut st, 1);
    assert!(st.route.dims.current(P).dim.is_main());
}
