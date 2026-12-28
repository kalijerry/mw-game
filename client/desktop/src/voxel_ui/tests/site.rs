//! 站点页专题分流与视图模型映射测试（覆盖五类专题 + 通用基座）。

use super::super::site_view::{build_view, classify};
use mw_items::ItemRegistry;
use mw_play::{SiteAction, SitePage, SiteValue};
use mw_ui::machine::Tone;
use mw_ui::{SiteLayout, SiteView};

fn act(key: &str) -> SiteAction {
    SiteAction {
        key: key.to_owned().into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    }
}

#[test]
fn site_kinds_route_to_their_specialized_layouts() {
    assert_eq!(classify("station", &[]), SiteLayout::PowerStation);
    // 这几类已换成控制台版面。
    for k in [
        "greenhouse_t3",
        "greenhouse_t4",
        "apiary_industrial",
        "charger",
    ] {
        assert_eq!(classify(k, &[]), SiteLayout::Console, "{k}");
    }
    for k in ["plant", "piece", "part"] {
        assert_eq!(classify(k, &[]), SiteLayout::Console, "{k}");
    }
    for k in [
        "farm_manager",
        "apiary_wood",
        "pond",
        "large_pond",
        "trap",
        "nursery",
        "sap_tap",
        "rain_catcher",
        "lab",
    ] {
        assert_eq!(classify(k, &[]), SiteLayout::BioFarm, "{k}");
    }
    for k in [
        "altar",
        "infusion",
        "furnace",
        "essence_terminal",
        "essence_tank",
        "essence_port",
        "essence_bench",
        "beam",
        "brew",
        "distill",
        "life_core",
        "reactor",
        "lattice",
        "research",
        "industry_research",
    ] {
        assert_eq!(classify(k, &[]), SiteLayout::EssenceResearch, "{k}");
    }
    for k in ["puzzle_sudoku", "puzzle_sequence", "puzzle_sweep"] {
        assert_eq!(classify(k, &[]), SiteLayout::General, "{k}");
    }
    // 单台小型发生器不是整厂电力，走控制台版面。
    for k in [
        "generator",
        "sewing",
        "enrich",
        "dye",
        "garden",
        "kitchen",
        "bay",
        "resolver",
        "exp_depot",
    ] {
        assert_eq!(classify(k, &[]), SiteLayout::Console, "{k}");
    }
    for k in [
        "vault_tower",
        "catalyst_forge",
        "tether",
        "compute",
        "antimatter",
    ] {
        assert_eq!(classify(k, &[]), SiteLayout::Console, "{k}");
    }
}

#[test]
fn station_and_research_pages_translate_to_rich_views() {
    let items = ItemRegistry::default();
    let station = SitePage {
        kind: "station".into(),
        rows: vec![
            ("station_power".into(), SiteValue::Text("13900".into())),
            ("station.turbine".into(), SiteValue::Text("5 / 8".into())),
            (
                "station_idle.turbine.2".into(),
                SiteValue::Key("station_no_steam".into()),
            ),
        ],
        actions: vec![
            act("scram_all"),
            act("valve:1:1 2 3:0"),
            act("core:2:4 5 6:1"),
        ],
    };
    let rows = vec![
        "总出力：13900".into(),
        "涡轮：5 / 8".into(),
        "涡轮 2 台：缺汽".into(),
    ];
    let tones = vec![Tone::Quiet, Tone::Running, Tone::Waiting];
    let view = build_view(&station, &rows, &tones, &station.actions, &items, &|_| 0);
    let SiteView::Power(pv) = view else {
        panic!("expected power view")
    };
    assert_eq!(pv.scram_all_idx, Some(0));
    assert_eq!(pv.scram_indices, vec![1]);
    assert_eq!(pv.running_units, 5);
    assert_eq!(pv.total_units, 8);
    assert_eq!(pv.fault_units, 1);

    let research = SitePage {
        kind: "research".into(),
        rows: vec![
            ("totals".into(), SiteValue::Text("rigid 4,flow 2".into())),
            (
                "research_state.a".into(),
                SiteValue::Key("research_ready".into()),
            ),
            (
                "research_state.b".into(),
                SiteValue::Key("research_done".into()),
            ),
            ("research.c".into(), SiteValue::Text("heat 3".into())),
        ],
        actions: vec![act("register"), act("unlock:a")],
    };
    let r_rows = vec![
        "谐质：刚 4，流 2".into(),
        "a".into(),
        "b".into(),
        "c".into(),
    ];
    let r_tones = vec![Tone::Quiet; 4];
    let rv = build_view(
        &research,
        &r_rows,
        &r_tones,
        &research.actions,
        &items,
        &|_| 0,
    );
    let SiteView::Essence(ev) = rv else {
        panic!("expected essence view")
    };
    assert_eq!(ev.chips.len(), 2);
    assert_eq!(ev.nodes.len(), 3);
    assert_eq!(ev.nodes[0].action_idx, Some(1));

    let idle = SitePage {
        kind: "station".into(),
        rows: vec![("station_power".into(), SiteValue::Text("0".into()))],
        actions: Vec::new(),
    };
    let iv = build_view(
        &idle,
        &["0 W".into()],
        &[Tone::Quiet],
        &idle.actions,
        &items,
        &|_| 0,
    );
    let SiteView::Power(ipv) = iv else {
        panic!("expected power view")
    };
    assert_eq!(ipv.load_ratio, 0.0);
}

#[test]
fn textile_buttons_have_labels() {
    let keys = ["sew_jacket", "sew_hood", "sew_jacket_t3", "sew_hood_t2"];
    for key in keys.iter().chain(&["cloth_back", "vat_back", "ore_back"]) {
        let text = super::super::site_research::button(key);
        assert!(!text.starts_with("ui.site."), "{text}");
    }
}

#[cfg(feature = "factory")]
#[test]
fn a_warehouse_takes_what_the_bag_holds() {
    let game = crate::test_world::standing();
    let mut vui = crate::voxel_ui::VoxelUi::new(&game).unwrap();
    let id = vui.ui.items().id("coal").unwrap();
    vui.ui.with_survival(|s| {
        let _ = s.inv.inv.insert(s.items, mw_items::ItemStack::new(id, 5));
    });
    let page = SitePage {
        kind: "bay".into(),
        rows: Vec::new(),
        actions: Vec::new(),
    };
    vui.show_site(&game, mw_world::BlockPos::new(0, 0, 0), &page, true);
    assert!(vui.site_button("put:coal:5").is_some());
    // 拿在手上时页面刷新，按钮还得在。
    vui.ui.with_survival(|s| {
        s.inv.cursor.0 = Some(mw_items::ItemStack::new(id, 5));
        let _ = s.inv.inv.remove(id, 5);
    });
    vui.show_site(&game, mw_world::BlockPos::new(0, 0, 0), &page, false);
    assert!(vui.site_button("put:coal:5").is_some());
}
