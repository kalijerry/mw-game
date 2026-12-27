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
        let raw = mw_content::survival::RAW.split_whitespace();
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
