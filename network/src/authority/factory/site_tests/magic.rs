//! 蒸馏器与谐质网络设备的站点页：交料、按按钮、取成品，页面种类和状态行。

use super::{host_with_block, FactoryHost, TERMINAL};
use mw_mod_factory::{apply_in, check_in, FactoryOp, FactoryStage, Intent, Kind};
use std::collections::BTreeMap;

fn page(host: &FactoryHost) -> mw_packs::SitePage {
    let data = host.window_data([TERMINAL.x, TERMINAL.y, TERMINAL.z]);
    mw_packs::SitePage::decode(&data.expect("站点页")).expect("可解码")
}

fn run(host: &mut FactoryHost, kind: Kind, item: &str, n: u32) {
    let intent = Intent {
        expect_rev: None,
        op: FactoryOp {
            kind,
            pos: [TERMINAL.x, TERMINAL.y, TERMINAL.z],
            item: item.into(),
            n,
        },
    };
    let checked = check_in(&host.view(), &intent).unwrap();
    let mut stage = FactoryStage::default();
    apply_in(&host.view(), &mut stage, &checked.plan).unwrap();
    host.commit(&stage).unwrap();
}

#[test]
fn herbs_go_into_the_distillery_and_extract_comes_back() {
    let (mut host, snap) = host_with_block("base:herb_distillery");
    run(&mut host, Kind::Insert, "herb_bundle", 2);
    for key in ["water_100", "power_on", "start"] {
        assert!(page(&host).actions.iter().any(|a| a.key == key), "{key}");
        run(&mut host, Kind::Configure, &format!("site:{key}"), 1);
    }
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 30_000)
        .unwrap();
    let (item, n) = page(&host)
        .actions
        .iter()
        .find_map(|a| mw_packs::parse_take(&a.key))
        .map(|(i, n)| (i.to_owned(), n))
        .expect("药草精应在出货盘");
    assert_eq!(item, "herb_extract");
    run(&mut host, Kind::Take, &item, n);
    let left = page(&host).actions;
    assert!(!left.iter().any(|a| mw_packs::parse_take(&a.key).is_some()));
}

#[test]
fn essence_network_devices_show_their_state() {
    for (block, kind) in [
        ("base:essence_terminal", "essence_terminal"),
        ("base:essence_tank", "essence_tank"),
        ("base:essence_converter", "essence_port"),
        ("base:essence_auto_workbench", "essence_bench"),
    ] {
        let (host, _) = host_with_block(block);
        let page = page(&host);
        assert_eq!(page.kind, kind);
        assert!(!page.rows.is_empty(), "{block}");
    }
}
