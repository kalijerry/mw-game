//! 种植装置能装的种子与农田的露天作物一一对应。
#![cfg(all(feature = "magic", feature = "farm"))]

#[test]
fn planter_takes_every_field_seed() {
    let field: Vec<&str> = mw_mod_farm::host::FIELD_CROPS
        .iter()
        .map(|c| c.seed)
        .collect();
    assert_eq!(field, mw_packs::PLANTER_SEEDS);
}
