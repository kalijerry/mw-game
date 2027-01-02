//! 方块与物品的对应：能挖掉的实心方块都要有掉落，作物和发光变体选取到本名物品。
use crate::world;
use mw_world::{BlockId, BlockRegistry};

/// 地貌装饰由世界线程负责物品绑定，这里先不查。
const OWNED_ELSEWHERE: [&str; 3] = ["base:panel", "gas_vent", "base:spring"];

/// 整板外观方块只给网格当贴图用，从不出现在世界里（见 mw-content 的 `PLATE_BLOCK`、`PLATE_BRICK_BLOCK`），没有物品。
const APPEARANCE_ONLY: [&str; 2] = ["base:plate_casing", "base:plate_brick"];

/// 明确配置为破坏无掉落的方块（与 `mw_sandbox::mapping::NO_DROP_BLOCKS` 一致）：
/// 雪层拆掉不白送雪块，切过的蛋糕整块消失，终境圣所的护盾晶柱击碎后直接消散，活塞臂不单独掉落物品。
const NO_DROP: [&str; 14] = [
    "base:snow_layer",
    "base:sanctum_crystal",
    "base:piston_head",
    "base:piston_head:east",
    "base:piston_head:south",
    "base:piston_head:west",
    "base:piston_head:up",
    "base:piston_head:down",
    // 切过的蛋糕不能收回。
    "base:cake_b1",
    "base:cake_b2",
    "base:cake_b3",
    "base:cake_b4",
    "base:cake_b5",
    "base:cake_b6",
];

/// 农耕玩法包的耕地、作物阶段与野生植物通过 `FarmPack::on_break_block` 动态结算掉落。
const FARM_DYNAMIC_DROPS: [&str; 6] = [
    "base:farmland",
    // 割过的纤维草还没长回来，拆了本来就不给东西（完整的那丛给两根纤维）。
    "base:wild_fiber_grass_cut",
    "base:crop_wheat_s1",
    "base:crop_wheat_s2",
    "base:crop_wheat_s3",
    "base:crop_wheat_s4",
];

/// 野生植物掉什么以服务端的规则表（`hand_use/base_farming/specs.rs`）为准，和同名物品无关：
/// `(方块, 掉落物品与件数)`，下面逐个实挖核对。
const PLANT_DROPS: [(&str, Option<(&str, u32)>); 6] = [
    ("base:cave_moss", Some(("moss_block", 1))),
    ("base:glow_mushroom", None),
    ("base:cave_crystal", None),
    ("base:glow_berry_vine", None),
    ("base:glow_berry_vine_lit", Some(("glow_berry", 1))),
    ("base:trunk_fungus_large", Some(("trunk_fungus", 2))),
];

#[test]
fn digging_wild_plants_follows_the_server_table() {
    for (block, want) in PLANT_DROPS {
        let mut w = world(2026);
        let b = &mut w.bench;
        b.set([2, 0, 0], block).unwrap();
        b.aim([2.05, 0.5, 0.5]);
        b.dig([2, 0, 0]).unwrap();
        if want.is_some() {
            let _ = b.beats_until(block, 3, |b| b.game.loose_items().next().is_some());
        } else {
            b.beats(3).unwrap();
        }
        let got: Vec<_> = b.game.loose_items().map(|d| (d.item, d.count)).collect();
        let want: Vec<_> = want
            .into_iter()
            .map(|(item, n)| (b.items.id(item).unwrap().0, n))
            .collect();
        assert_eq!(got, want, "{block}");
    }
}

/// 平缓地表的 1/8..7/8 松散表层（与 `mw_sandbox::mapping::is_no_drop` / `base:snow_layer` 一致）破坏无掉落。
fn is_loose_layer(name: &str) -> bool {
    let Some((material, layer)) = name
        .strip_prefix("base:loose_")
        .and_then(|s| s.rsplit_once('_'))
    else {
        return false;
    };
    matches!(material, "grass" | "dirt" | "gravel" | "snow")
        && matches!(layer, "1" | "2" | "3" | "4" | "5" | "6" | "7")
}

#[test]
fn every_breakable_block_drops_an_item() {
    let w = world(2026);
    let game = &w.bench.game;
    let reg = game.registry();
    let mut missing = Vec::new();
    for raw in 1..reg.len() as u32 {
        let id = BlockId(raw);
        let Some(def) = reg.def(id) else { continue };
        if def.liquid || reg.break_ms(id) == mw_world::UNBREAKABLE {
            continue;
        }
        if OWNED_ELSEWHERE.iter().any(|x| def.name.contains(x))
            || APPEARANCE_ONLY.contains(&def.name.as_str())
            || NO_DROP.contains(&def.name.as_str())
            || is_loose_layer(&def.name)
            || FARM_DYNAMIC_DROPS.contains(&def.name.as_str())
            || PLANT_DROPS.iter().any(|(b, _)| *b == def.name)
        {
            continue;
        }
        // 停用的旧方块只保留编号：没有放置物品，世界里也不生成。
        let key = def.name.strip_prefix("base:").unwrap_or(&def.name);
        // 停用方块的各朝向也一样。
        let plain = key.split_once(':').map_or(key, |(plain, _)| plain);
        if mw_content::shard_items::is_retired(plain) {
            continue;
        }
        // 整机的占位格：拆它就是拆整台，掉落记在主格上。
        if matches!(def.body, Some(mw_world::Body::Fill(_))) {
            continue;
        }
        // 设备部件的发光变体（`_ready`、`_lit`）拆下来是本名的物品。
        let base = def
            .name
            .strip_prefix("base:")
            .map(mw_world::glow::base_name)
            .and_then(|name| reg.lookup(&format!("base:{name}")));
        let bound = game
            .bindings()
            .item_of(id)
            .or_else(|| base.and_then(|b| game.bindings().item_of(b)));
        if bound.is_none() {
            missing.push(def.name.clone());
        }
    }
    assert!(missing.is_empty(), "拆了没有掉落的方块：{missing:?}");
}

#[test]
fn crop_growth_stages_pick_as_their_seed_and_are_not_placeable() {
    let w = world(2026);
    let (items, game) = (&w.bench.items, &w.bench.game);
    let seed = items.id("seed_wheat").expect("小麦种子");
    assert_eq!(game.bindings().block_of(seed), None);
    for stage in 1..=4 {
        let name = format!("base:crop_wheat_s{stage}");
        let id = game.registry().lookup(&name).expect(&name);
        assert_eq!(game.bindings().item_of(id), Some(seed), "{name}");
    }
}

#[test]
fn glow_variants_pick_as_their_base_block_item() {
    let w = world(2026);
    let (items, game) = (&w.bench.items, &w.bench.game);
    let checked = (1..game.registry().len() as u32)
        .filter_map(|raw| {
            let id = BlockId(raw);
            let def = game.registry().def(id)?;
            let base = mw_world::glow::base_name(&def.name);
            let own = def
                .name
                .strip_prefix("base:")
                .is_some_and(|k| items.id(k).is_some());
            // 同名独立物品（如辉光玻璃 `vault_glass_lit`）保留自身映射。
            if base == def.name || own {
                return None;
            }
            let want = game.bindings().item_of(game.registry().lookup(base)?)?;
            assert_eq!(game.bindings().item_of(id), Some(want), "{}", def.name);
            Some(())
        })
        .count();
    assert!(checked > 0, "应至少核对一个发光变体");
}
