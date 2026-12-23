//! 验证 17 个后期地形方块的真实物理与光效属性，以及既有编号顺序不变量。

use mw_mod_worldext::Generators;
use mw_world::{BlockRegistry, Shape};

const SEED: i64 = 17;

fn def_of<'a>(g: &'a Generators, name: &str) -> &'a mw_world::BlockDef {
    let id = g
        .blocks()
        .lookup(&format!("base:{name}"))
        .unwrap_or_else(|| panic!("缺失方块 {name}"));
    g.blocks().def(id).unwrap()
}

#[test]
fn late_blocks_keep_exact_id_order() {
    let g = Generators::new(SEED).unwrap();
    let id = |n: &str| g.blocks().lookup(&format!("base:{n}")).unwrap().0;
    assert_eq!(id("landmark_arch") - id("hardpan"), 16);
    assert_eq!(id("ruin_archive"), id("landmark_arch") + 1);
}

#[test]
fn flora_blocks_are_non_solid_transparent_waving_and_instant() {
    let g = Generators::new(SEED).unwrap();
    for name in [
        "flora_cattail",
        "flora_kelp",
        "flora_leaf_pile",
        "flora_water_lily",
        "flora_water_weed",
    ] {
        let d = def_of(&g, name);
        assert!(!d.solid, "{name} 应为非实心");
        assert!(!d.opaque, "{name} 应不遮挡相邻面");
        assert!(d.needs_support, "{name} 应需要支撑");
        assert!(d.waving, "{name} 应随风摆动");
        assert_eq!(d.break_ms, 0, "{name} 应瞬间破坏");
    }
}

#[test]
fn cave_glow_blocks_and_columns_match_spec() {
    let g = Generators::new(SEED).unwrap();
    let moss = def_of(&g, "cave_moss");
    assert_eq!(moss.emission, 2);
    assert!(moss.solid && moss.opaque);

    let mush = def_of(&g, "glow_mushroom");
    assert_eq!(mush.emission, 4);
    assert!(!mush.solid && !mush.opaque && mush.needs_support);

    let crystal = def_of(&g, "cave_crystal");
    assert_eq!(crystal.emission, 6);
    assert!(!crystal.solid && !crystal.opaque && crystal.needs_support);

    for col in ["stalagmite", "stalactite"] {
        let d = def_of(&g, col);
        assert!(d.solid, "{col} 应参与碰撞");
        assert!(!d.opaque, "{col} 应不遮挡相邻面");
        assert!(matches!(d.shape, Shape::Boxes(_)), "{col} 应为窄柱形");
        let id = g.blocks().lookup(&format!("base:{col}")).unwrap();
        assert!(g.blocks().is_partial(id), "{col} 应被视为非整格");
    }
}
