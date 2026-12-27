//! 谐工作台的生存来源、两路库存、控制器和存档。
#![cfg(feature = "factory")]
use mw_items::{Grid, ItemStack};
use mw_runtime::sites::{world_link::Stocked, Site};

#[test]
fn from_raw_material_to_all_tools() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let craft = |keys: &str, expected: &str| {
        let mut grid = Grid::new(3, 3);
        for (slot, k) in keys.split_whitespace().enumerate() {
            grid.cells
                .set(slot, Some(ItemStack::new(items.id(k).expect(k), 1)));
        }
        let stack = grid.craft_once(&items, &recipes).expect(expected);
        assert_eq!(items.get(stack.item).key, expected);
        assert!(stack.count > 0);
    };
    craft("quartz coal fiber", "harmony_dust");
    craft("glass glass harmony_dust", "essence_vial");
    craft("essence_vial grass", "research_sample");
    craft("plank fiber harmony_dust", "harmony_guide");
    craft("harmony_guide fiber", "research_log");
    craft("research_log glass quartz", "harmony_scanner");
    craft("harmony_scanner rod_bronze", "field_surveyor");
    craft("research_sample herb_bundle", "sample_supplement");
    craft("research_log fiber", "essence_tank_label");
    craft("essence_tank_label glass", "essence_filter");
    craft("essence_filter plate_bronze", "feed_grate_filter");
    craft("research_sample research_log", "essence_extract_pattern");
    craft("essence_extract_pattern quartz", "replicate_template");
    craft("essence_vial glass plate_bronze", "essence_cell_t1");
    craft(
        "essence_cell_t1 essence_cell_t1 gear_bronze",
        "essence_cell_t2",
    );
    craft(
        "essence_cell_t2 essence_cell_t2 iron_plate",
        "essence_cell_t3",
    );
    craft("plate_bronze harmony_dust stone", "node_cap");
    craft("node_cap essence_vial quartz", "node_core");
    craft("node_core rod_bronze glass", "essence_tower");
    craft("harmony_guide plank plate_bronze", "essence_workbench");
    craft("research_log gear_bronze iron_plate", "data_press");
    craft("replicate_template gear_bronze glass", "replicator");
    craft("feed_grate_filter gear_bronze", "essence_mixer");
    craft("essence_tank essence_filter", "constant_water_tank");
    craft("node_cap coal glass", "beam_sink");
    craft("research_log rod_bronze harmony_dust", "relay_binder");
    craft("relay_binder plate_bronze", "relay_port");
    craft("relay_port harmony_scanner", "relay_reader");
    craft("relay_reader glass", "essence_terminal_portable");
    craft("relay_port essence_cell_t1", "freq_vault_harmony");
    craft("relay_port essence_filter", "essence_demand_link");
    craft("harmony_scanner plate_bronze", "essence_comparator");
    craft("essence_comparator gear_bronze", "essence_hysteresis");
    craft("essence_pipe gear_bronze", "essence_valve");
    craft("essence_valve essence_comparator", "feed_mode_switch");
    craft("research_log harmony_dust", "arm_action_card");
    craft("arm_action_card gear_bronze rod_bronze", "timed_arm");
}
use mw_packs::net_lab::{Lab, BLOCK, FEED, ID, ROUTES};
fn put(s: &mut Lab, k: &str) {
    s.edit("store", &[k, "1"]).unwrap();
}
#[test]
fn every_route_consumes_both_lanes_and_returns_its_tool() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let sources = mw_play::source_book(&items, &recipes);
    assert!(mw_packs::has_site_page(BLOCK));
    assert!(mw_packs::pack_sites()
        .sites
        .iter()
        .any(|s| s.block == BLOCK && s.target == ID));
    let mut s = Lab::place(&[]).unwrap();
    for &(tool, raw, out) in ROUTES {
        assert_eq!(s.recipe(), (tool, raw, out));
        assert!(
            sources
                .of(out)
                .iter()
                .any(|v| v.needs.iter().any(|k| k == tool)),
            "{out}"
        );
        put(&mut s, tool);
        put(&mut s, raw);
        put(&mut s, FEED[0]);
        assert!(!s.advance(0, 8000, 0));
        put(&mut s, FEED[1]);
        assert!(s.edit("next", &[]).is_err());
        let mut split = s.clone();
        split.advance(0, 2500, 0);
        split = Lab::decode(&split.encode()).unwrap();
        split.advance(2500, 6000, 0);
        s.advance(0, 6000, 0);
        assert_eq!(s, split);
        assert_eq!(s.stock(), [(out.into(), 1)]);
        assert_eq!(s.levels(), [0, 0, 0, 4]);
        s.edit("unload", &[out, "1"]).unwrap();
        assert!(s.edit("unload", &[out, "1"]).is_err());
        s.edit("eject", &[]).unwrap();
        assert_eq!(s.held(), [(tool.into(), 1)]);
        s.edit("unload", &[tool, "1"]).unwrap();
        assert!(s.held().is_empty());
        s.edit("next", &[]).unwrap();
    }
}
#[test]
fn balance_interlocks_and_valve_preserve_the_batch() {
    let mut s = Lab::default();
    for k in [
        "field_surveyor",
        "grass",
        "timed_arm",
        "essence_valve",
        "beam_sink",
        "essence_hysteresis",
        FEED[0],
        FEED[0],
        FEED[0],
        FEED[1],
    ] {
        put(&mut s, k)
    }
    assert!(s.flags().2);
    s.edit("dump", &[]).unwrap();
    assert!(!s.advance(0, 3000, 0));
    put(&mut s, FEED[1]);
    assert!(!s.flags().2);
    s.advance(3000, 4100, 0);
    s.edit("valve", &[]).unwrap();
    assert!(!s.advance(4100, 9000, 0));
    s.edit("valve", &[]).unwrap();
    s.advance(9000, 9900, 0);
    assert_eq!(s.stock(), [("research_sample".into(), 1)]);
    assert_eq!(s.levels(), [1, 1, 0, 4]);
    assert!(Lab::decode(&s.encode()[1..]).is_err());
}
#[test]
fn capacity_and_demand_limit_acceptance() {
    for (k, n) in [
        ("essence_cell_t1", 8),
        ("essence_cell_t2", 16),
        ("essence_cell_t3", 32),
    ] {
        let mut s = Lab::default();
        put(&mut s, k);
        assert_eq!(s.levels()[3], n);
        assert_eq!(s.accepts("essence_cell_t1"), 0);
        put(&mut s, "essence_demand_link");
        assert_eq!(s.accepts(FEED[0]), 0);
        put(&mut s, "essence_comparator");
        for _ in 0..3 {
            put(&mut s, "grass")
        }
        put(&mut s, FEED[0]);
        put(&mut s, FEED[0]);
        assert_eq!(s.accepts(FEED[0]), 0);
        put(&mut s, FEED[1]);
        assert_eq!(s.accepts(FEED[0]), 1);
        put(&mut s, "feed_mode_switch");
        assert_eq!(s.accepts(FEED[0]), 0);
    }
}
#[test]
fn lab_quests_match_their_chapters() {
    use mw_packs::quests::{default_layers, Book};
    let layers = default_layers(|_| true).unwrap();
    let (quests, err) = Book::build(&layers);
    assert!(err.is_empty(), "{err:?}");
    for issue in quests.quality() {
        assert!(
            !issue.id.starts_with("magic:lab_")
                && !matches!(issue.id.as_str(), "magic:research" | "magic:exchange"),
            "{issue:?}"
        );
    }
    let names: std::collections::BTreeMap<_, _> =
        include_str!("../../../assets/packs/default/lang/zh_cn.txt")
            .lines()
            .filter_map(|l| l.strip_prefix("item.")?.split_once(" = "))
            .collect();
    for (k, doc) in [
        (
            "magic:exchange",
            include_str!("../../../docs/design/quests/magic-exchange.md"),
        ),
        (
            "magic:research",
            include_str!("../../../docs/design/quests/magic-research.md"),
        ),
    ] {
        let chapter = quests.chapters().iter().find(|c| c.id == k).unwrap();
        assert_eq!(
            quests.table(chapter, &|k| names.get(k).copied().unwrap_or(k).to_owned()),
            doc
        );
    }
}

#[test]
fn two_players_can_feed_one_registered_bench() {
    use mw_runtime::{sites::SiteViews, BlockPos, RawCmd, WorldConfig};
    let mut w = mw_packs::pack_sites()
        .modules
        .build(WorldConfig::default())
        .unwrap();
    for (i, (player, cmd)) in [
        (1, "place 17 3 8"),
        (1, "store 17 3 8 field_surveyor 1"),
        (1, "store 17 3 8 grass 1"),
        (2, "store 17 3 8 harmony_dust 1"),
        (2, "store 17 3 8 essence_vial 1"),
    ]
    .into_iter()
    .enumerate()
    {
        w.submit(RawCmd {
            player,
            op: i as u64 + 1,
            expected_revision: w.revision(ID).unwrap(),
            target: ID.into(),
            payload: cmd.as_bytes().to_vec(),
        })
        .unwrap();
    }
    w.advance(6000).unwrap();
    let page = mw_packs::describe_site(&w, [17, 3, 8]).unwrap();
    assert_eq!(page.kind, "essence_lab");
    assert!(mw_packs::site_action(&w, [17, 3, 8], "lab_next").is_none());
    assert!(mw_packs::site_action(&w, [17, 3, 8], "put:grass:1").is_some());
    let (_, v) = w.snapshot::<SiteViews<Lab>>().unwrap();
    assert_eq!(
        v.get(&BlockPos::new(17, 3, 8)).unwrap().stock(),
        [("research_sample".into(), 1)]
    );
}
