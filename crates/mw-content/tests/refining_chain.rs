//! 钛和硅要过完整的提纯工序：沙子不能一步变成钛或晶锭，且从原料能走通整条链。

use std::collections::BTreeSet;

use mw_content::survival::{reachable_with_fluids, HOME_RAW};
use mw_items::FluidRecipe;

fn makers(fluid_or_item: &str) -> Vec<FluidRecipe> {
    let book = mw_content::station_book().unwrap();
    book.fluids()
        .iter()
        .filter(|r| {
            r.fluids_out.iter().any(|(k, _)| k == fluid_or_item)
                || r.items_out.iter().any(|(k, _)| k == fluid_or_item)
        })
        .cloned()
        .collect()
}

fn takes(r: &FluidRecipe, key: &str) -> bool {
    r.items_in.iter().any(|(k, _)| k == key) || r.fluids_in.iter().any(|(k, _)| k == key)
}

#[test]
fn each_step_needs_the_previous_one() {
    for (out, need) in [
        ("crude_titanium_tetrachloride", "titanium_sand"),
        ("titanium_tetrachloride", "crude_titanium_tetrachloride"),
        ("trichlorosilane", "crude_trichlorosilane"),
        ("titanium_cake", "titanium_tetrachloride"),
        ("titanium_sponge", "titanium_cake"),
        ("polysilicon", "trichlorosilane"),
        ("boule_silicon", "polysilicon"),
    ] {
        let found = makers(out);
        assert!(!found.is_empty(), "{out} 没有来源");
        assert!(found.iter().all(|r| takes(r, need)), "{out} 绕过了 {need}");
    }
    assert!(makers("crude_trichlorosilane")
        .iter()
        .all(|r| takes(r, "raw_silicon") || takes(r, "silicon_tetrachloride")));
    assert!(makers("molten_titanium")
        .iter()
        .all(|r| takes(r, "titanium_sponge") || takes(r, "ingot_titanium")));
}

#[test]
fn chains_run_from_home_resources() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let (have, fluids) =
        reachable_with_fluids(&items, &recipes, HOME_RAW.split_whitespace(), |_| true).unwrap();
    let want = ["ingot_titanium", "boule_silicon", "magnesium", "lye"];
    let missing: BTreeSet<_> = want.iter().filter(|k| !have.contains(**k)).collect();
    assert!(missing.is_empty(), "够不到 {missing:?}");
    assert!(have.contains("chloride_residue"), "精馏没有残渣");
    for f in ["chlorine", "hydrogen_chloride", "silicon_tetrachloride"] {
        assert!(fluids.contains(f), "够不到 {f}");
    }
}

/// 提纯链上的工位本身不能要钛或晶锭来造，否则开不了头。
#[test]
fn chains_start_without_their_own_products() {
    let (items, recipes) = mw_content::default_items().unwrap();
    let allowed = |s: &str| s != "crystal_puller";
    let (have, _) =
        reachable_with_fluids(&items, &recipes, HOME_RAW.split_whitespace(), allowed).unwrap();
    for k in ["ingot_titanium", "polysilicon", "crystal_puller_t5"] {
        assert!(have.contains(k), "开头够不到 {k}");
    }
}
