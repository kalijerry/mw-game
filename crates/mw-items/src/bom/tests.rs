//! BOM 求解器核心单测：循环阻断、余料复用、多源库存池中间品扣减。

use super::*;
use crate::bookmark::PreferredRecipe;
use crate::flow::FlowBook;
use crate::item::{ItemRegistry, ItemStack};
use crate::player::PlayerInv;
use crate::recipe::{Kind, Recipe, RecipeRegistry};

fn items() -> ItemRegistry {
    let json = r#"{"items":[
        {"key":"plank","name":"Plank","category":"material"},
        {"key":"stick","name":"Stick","category":"material"},
        {"key":"torch","name":"Torch","category":"other"},
        {"key":"ladder","name":"Ladder","category":"block"},
        {"key":"iron_ingot","name":"Iron Ingot","category":"material"},
        {"key":"iron_block","name":"Iron Block","category":"block"},
        {"key":"iron_nugget","name":"Iron Nugget","category":"material"},
        {"key":"gear","name":"Gear","category":"material"},
        {"key":"frame","name":"Frame","category":"device"}
    ]}"#;
    ItemRegistry::from_json(json).unwrap()
}

fn add(
    reg: &mut RecipeRegistry,
    it: &ItemRegistry,
    id: &str,
    st: &str,
    ins: &[(&str, u32)],
    out: (&str, u32),
) {
    let inputs = ins
        .iter()
        .map(|(k, n)| ItemStack::new(it.id(k).unwrap(), *n))
        .collect();
    let kind = Kind::Process {
        inputs,
        time_ms: 0,
        energy: 0,
    };
    let output = ItemStack::new(it.id(out.0).unwrap(), out.1);
    reg.add(Recipe {
        id: id.into(),
        station: st.into(),
        kind,
        output,
    })
    .unwrap();
}

#[test]
fn cycle_guard_breaks_ingot_block_nugget_loops_without_overflow() {
    let it = items();
    let mut r = RecipeRegistry::default();
    add(
        &mut r,
        &it,
        "pack_b",
        "workbench",
        &[("iron_ingot", 9)],
        ("iron_block", 1),
    );
    add(
        &mut r,
        &it,
        "unpack_b",
        "workbench",
        &[("iron_block", 1)],
        ("iron_ingot", 9),
    );
    add(
        &mut r,
        &it,
        "pack_i",
        "workbench",
        &[("iron_nugget", 9)],
        ("iron_ingot", 1),
    );
    add(
        &mut r,
        &it,
        "unpack_i",
        "workbench",
        &[("iron_ingot", 1)],
        ("iron_nugget", 9),
    );
    let book = FlowBook::new(&it, &r, &[]);
    let t = [BomTarget::new("iron_block", 1)];
    let empty = IngredientPool::new();
    let s = solve_targets(
        &book,
        &it,
        &t,
        &PreferredRecipe::new(),
        &empty,
        BomOptions::default(),
    );
    assert!(s.cycle_broken && !s.cycle_keys.is_empty());

    let pref = PreferredRecipe::from([("iron_ingot".into(), "unpack_b".into())]);
    let s2 = solve_targets(&book, &it, &t, &pref, &empty, BomOptions::default());
    assert!(s2.cycle_broken && s2.cycle_keys.contains(&"iron_block".into()));
    assert!(s2.cycle_keys.contains(&"iron_ingot".into()));
}

#[test]
fn leftover_reuse_merges_excess_across_branches() {
    let it = items();
    let mut r = RecipeRegistry::default();
    add(
        &mut r,
        &it,
        "mk_stick",
        "hand",
        &[("plank", 2)],
        ("stick", 4),
    );
    add(
        &mut r,
        &it,
        "mk_torch",
        "hand",
        &[("stick", 2)],
        ("torch", 1),
    );
    add(
        &mut r,
        &it,
        "mk_ladder",
        "workbench",
        &[("stick", 2)],
        ("ladder", 1),
    );
    let book = FlowBook::new(&it, &r, &[]);
    let t = [BomTarget::new("torch", 1), BomTarget::new("ladder", 1)];
    let s = solve_targets(
        &book,
        &it,
        &t,
        &PreferredRecipe::new(),
        &IngredientPool::new(),
        BomOptions::default(),
    );
    let stick = s.nodes.iter().find(|n| n.item_key == "stick").unwrap();
    assert_eq!((stick.runs, stick.reused_leftover), (1, 2));
    assert!(s.leftovers.is_empty());
    assert_eq!(
        s.raw_materials
            .iter()
            .find(|x| x.item_key == "plank")
            .unwrap()
            .need,
        2
    );
}

#[test]
fn held_intermediates_multi_source_pool_exact_diff() {
    let it = items();
    let mut r = RecipeRegistry::default();
    add(
        &mut r,
        &it,
        "mk_gear",
        "workbench",
        &[("iron_ingot", 4)],
        ("gear", 1),
    );
    add(
        &mut r,
        &it,
        "mk_frame",
        "assembler",
        &[("gear", 12)],
        ("frame", 1),
    );
    let book = FlowBook::new(&it, &r, &[]);
    let gid = it.id("gear").unwrap();
    let mut player = PlayerInv::new();
    player.inv.set(9, Some(ItemStack::new(gid, 2)));
    player.pack = crate::Inventory::new(4);
    player.pack.set(0, Some(ItemStack::new(gid, 3)));
    let mut pool = IngredientPool::from_player(&it, &player);
    pool.add_item(StockSource::OpenContainer, "gear", 5);
    assert_eq!(pool.total("gear"), 10);

    let t = [BomTarget::new("frame", 1)];
    let on = BomOptions {
        reuse_held_intermediates: true,
        max_depth: 32,
    };
    let off = BomOptions {
        reuse_held_intermediates: false,
        max_depth: 32,
    };
    let a = solve_targets(&book, &it, &t, &PreferredRecipe::new(), &pool, on);
    let b = solve_targets(&book, &it, &t, &PreferredRecipe::new(), &pool, off);
    let na = a
        .raw_materials
        .iter()
        .find(|x| x.item_key == "iron_ingot")
        .unwrap()
        .need;
    let nb = b
        .raw_materials
        .iter()
        .find(|x| x.item_key == "iron_ingot")
        .unwrap()
        .need;
    assert_eq!((na, nb, nb - na), (8, 48, 40));
}
