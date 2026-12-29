//! 改装舱玩法包绑定与站点页行为验收。
#![cfg(feature = "magic")]

use mw_packs::{
    describe_site, has_site_page, pack_sites, site_action, SiteValue, AUGMENT_BLOCK, AUGMENT_ID,
};
use mw_runtime::{RawCmd, World, WorldConfig};

fn send(sim: &mut World, op: u64, text: &str) -> Result<Vec<u8>, String> {
    sim.submit(RawCmd {
        player: 1,
        op,
        expected_revision: sim.revision(AUGMENT_ID).unwrap(),
        target: AUGMENT_ID.into(),
        payload: text.as_bytes().to_vec(),
    })
    .map(|r| r.output)
    .map_err(|e| format!("{e:?}"))
}

#[test]
fn augment_pod_is_bound_and_roundtrips_through_site_page() {
    let packs = pack_sites();
    let found = packs
        .sites
        .iter()
        .find(|s| s.block == AUGMENT_BLOCK)
        .expect("改装舱有站点绑定");
    assert_eq!((found.target, found.place_args), (AUGMENT_ID, ""));
    assert!(has_site_page(AUGMENT_BLOCK));
    assert!(has_site_page("base:augment_pod:east"));

    let mut sim = packs.modules.build(WorldConfig::default()).unwrap();
    send(&mut sim, 1, "place 1 2 3").unwrap();
    send(&mut sim, 2, "fill 1 2 3 tough 10").unwrap();

    let page = describe_site(&sim, [1, 2, 3]).expect("改装舱站点页");
    assert_eq!(page.kind, "augment_pod");
    assert!(page
        .rows
        .contains(&("augment_slots".into(), SiteValue::Text("0 / 5".into()))));
    assert!(page.rows.contains(&(
        "augment_night_vision".into(),
        SiteValue::Key("augment_off".into())
    )));

    let install = site_action(&sim, [1, 2, 3], "augment_install_night_vision").unwrap();
    send(
        &mut sim,
        3,
        &format!("{} 1 2 3 {}", install.op, install.args),
    )
    .unwrap();

    let after = describe_site(&sim, [1, 2, 3]).unwrap();
    assert!(after
        .rows
        .contains(&("augment_slots".into(), SiteValue::Text("1 / 5".into()))));
    assert!(after.rows.contains(&(
        "augment_night_vision".into(),
        SiteValue::Key("augment_on".into())
    )));
    assert!(after
        .rows
        .contains(&("augment_tough".into(), SiteValue::Text("0 / 100".into()))));

    let remove = site_action(&sim, [1, 2, 3], "augment_remove_night_vision").unwrap();
    send(&mut sim, 4, &format!("{} 1 2 3 {}", remove.op, remove.args)).unwrap();

    let refunded = describe_site(&sim, [1, 2, 3]).unwrap();
    assert!(refunded
        .rows
        .contains(&("augment_slots".into(), SiteValue::Text("0 / 5".into()))));
    assert!(refunded
        .rows
        .contains(&("augment_tough".into(), SiteValue::Text("5 / 100".into()))));
}
