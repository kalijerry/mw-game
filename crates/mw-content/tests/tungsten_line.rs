//! 钨要走多步线：破碎成精矿、化工浸出、氢还原、烧结，熔铸成形都要五档以上的机器。

use mw_content::shard_blocks::register_shell_blocks;
use mw_content::Content;
use mw_world::{BlockRegistry, Registry};

const PARTS: [&str; 4] = [
    "ingot_tungsten",
    "plate_tungsten",
    "gear_tungsten",
    "rod_tungsten",
];

/// 钨粉只在钨还原炉里还原，造炉子要五档控制板，它的成品芯片出自封装厂工序，本包当外部供料。
/// 炉子和信息时代工程本身不用钨，由 mw-play 的 era_parts 核对。
fn raw() -> impl Iterator<Item = &'static str> {
    use mw_content::survival::{PLANT_CHIPS, RAW};
    [RAW, PLANT_CHIPS]
        .into_iter()
        .flat_map(str::split_whitespace)
}

#[test]
fn only_late_foundries_make_tungsten_parts() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let chem = Content::load_shell_chem(&items, &recipes, &reg).unwrap();
    let shell = Content::load_shell(&items, &recipes, &reg).unwrap();
    let mut made_late = std::collections::BTreeSet::new();
    for tier in 1..=7u8 {
        for stem in ["press", "lathe", "former", "furnace", "caster", "melter"]
            .into_iter()
            .chain(["foundry_controller", "chem_controller"])
        {
            let Some(block) = reg.lookup(&format!("base:{stem}_t{tier}")) else {
                continue;
            };
            for c in [&chem, &shell] {
                for r in c.recipes_for(block) {
                    for (item, _) in &r.outputs {
                        let key = items.get(mw_items::ItemId(*item)).key.as_str();
                        if !PARTS.contains(&key) {
                            continue;
                        }
                        assert!(tier >= 5, "{stem}_t{tier} 做得出 {key}");
                        made_late.insert(key.to_owned());
                    }
                }
            }
        }
    }
    assert_eq!(
        made_late.len(),
        PARTS.len(),
        "五档以上做得出的只有 {made_late:?}"
    );
}

#[test]
fn the_whole_line_is_reachable_from_ore() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let reach = |skip: &str| {
        let raw = raw();
        mw_content::survival::reachable_from(&items, &recipes, raw.filter(|k| *k != skip), |_| true)
            .unwrap()
    };
    let (all, no_ore) = (reach(""), reach("ore_tungsten"));
    for k in ["tungsten_concentrate", "tungsten_oxide", "powder_tungsten"]
        .into_iter()
        .chain(PARTS)
    {
        assert!(all.contains(k), "{k} 从矿石做不出来");
        assert!(!no_ore.contains(k), "{k} 不用钨矿就能做");
    }
}

#[test]
fn ore_supplies_filament_and_repairs_require_reinspection() {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items": []}"#).unwrap();
    let raw = raw();
    let have = mw_content::survival::reachable_from(&items, &recipes, raw, |_| true).unwrap();
    assert!(have.contains("w_filament"));
    let book = mw_content::station_book().unwrap();
    let retest = book
        .fluids()
        .iter()
        .find(|r| r.items_in == [("bench_reseal".into(), 1)])
        .unwrap();
    assert_eq!(retest.items_out, [("bench_pending".into(), 1)]);
}

/// 线控制器四路齐套才开批。八件全合格可并成两组，正好装一架。
#[test]
fn four_feeds_make_one_rack_after_full_inspection() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let shell = Content::load_shell(&items, &recipes, &reg).unwrap();
    let line = reg.lookup("base:assembly_line_controller_t6").unwrap();
    let id = |key: &str| items.id(key).unwrap().0;
    let find = |key: &str| {
        shell
            .recipes_for(line)
            .iter()
            .find(|r| r.outputs[0].0 == id(key) && r.inputs.len() > 1)
            .unwrap()
    };
    let batch = find("bench_pending");
    let feeds = [
        "bench_electrics",
        "bench_mechanics",
        "bench_jig",
        "bench_harness",
    ];
    assert_eq!(batch.inputs, feeds.map(|key| (id(key), 8)));
    assert_eq!(batch.outputs, [(id("bench_pending"), 8)]);
    assert_eq!(batch.modes[0].duration_ms, 16_000);
    let bank = find("bench_bank");
    assert_eq!(bank.inputs, [(id("bench_pass"), 4), (id("bench_bus"), 1)]);
    assert_eq!(bank.outputs, [(id("bench_bank"), 1)]);
    let rack = find("bench_rack");
    assert_eq!(rack.inputs, [(id("bench_bank"), 2), (id("bench_frame"), 2)]);
    assert_eq!(rack.outputs, [(id("bench_rack"), 1)]);
}
