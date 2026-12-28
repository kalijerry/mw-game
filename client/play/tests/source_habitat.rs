//! 世界里生成的东西要写明高度和生态，并且和生成器的实际结果对得上。

use mw_items::source::Habitat;
use mw_world::{BlockRegistry, ChunkPos, LocalPos, Registry};
use mw_worldgen::{Palette, WorldGen};

fn habitats(item: &str) -> Vec<Habitat> {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    book.of(item)
        .iter()
        .filter_map(|s| s.habitat.clone())
        .collect()
}

#[test]
fn ores_state_heights_and_tool() {
    let iron = &habitats("iron_ore")[0];
    let (low, high) = iron.heights.unwrap();
    let (from, to) = iron.peak.unwrap();
    assert!(low <= from && from <= to && to <= high, "{iron:?}");
    assert!(iron.biomes.is_empty() && iron.tool.is_some());

    // 生成器放出来的铁矿都落在写明的高度里。
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let ore = palette.ore[0];
    let ids = mw_worldgen::home_ores::HOME_ORE_BLOCKS.map(|n| {
        reg.lookup(n)
            .or_else(|| reg.register(mw_world::BlockDef::solid(n, 1)).ok())
    });
    // 和宿主一样挂上各个矿脉阶段。
    let mut world = WorldGen::standard(2026, palette);
    mw_worldgen::home_ores::mount(&mut world, ids);
    mw_worldgen::abundance::mount(&mut world);
    let mut found = 0u32;
    for (cx, cz) in (-8..8).flat_map(|x| (-8..8).map(move |z| (x, z))) {
        for cy in 0..7 {
            let chunk = world.chunk(ChunkPos::new(cx, cy, cz));
            for i in 0..4096u16 {
                let at = LocalPos {
                    x: (i % 16) as u8,
                    y: (i / 256) as u8,
                    z: (i / 16 % 16) as u8,
                };
                if chunk.get(at) == ore {
                    let y = cy * 16 + i64::from(at.y);
                    assert!((low..=high).contains(&y), "y={y} 不在 {low}..={high}");
                    found += 1;
                }
            }
        }
    }
    assert!(found > 0);
    // 写明的常见程度和实际生成的数量是一个量级（这里取了 256 个区块竖列）。
    let said = f64::from(iron.amount.unwrap()) / 1000.0;
    let real = f64::from(found) / 256.0;
    assert!(
        real > said * 0.6 && real < said * 1.6,
        "写 {said}，实际 {real}"
    );
}

#[test]
fn surface_things_state_biomes() {
    let sand = habitats("red_sand");
    assert_eq!(sand[0].biomes, ["ui.habitat.biome.redsand"]);
    assert!(sand[0].heights.is_none());
}

#[test]
fn every_habitat_line_has_text() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    let zh = mw_core::i18n::BUILTIN_ZH_CN;
    let mut seen = 0;
    for id in items.ids() {
        for habitat in book
            .of(&items.get(id).key)
            .iter()
            .filter_map(|s| s.habitat.as_ref())
        {
            for key in habitat.biomes.iter().chain([&habitat.place]) {
                assert!(zh.contains(&format!("\n{key} = ")), "缺语言条目 {key}");
            }
            seen += 1;
        }
    }
    assert!(seen > 40, "{seen}");
}

#[test]
fn ruin_chests_state_odds_and_empty_chests_are_not_listed() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    let cards: Vec<_> = book
        .of("iron_ingot")
        .iter()
        .filter(|s| s.note.ends_with("_chest"))
        .collect();
    // 只剩地下遗迹一张，逐层写几率。
    assert_eq!(cards.len(), 1, "{cards:?}");
    let layers: Vec<_> = cards[0]
        .chests
        .iter()
        .map(|c| (c.place.as_str(), c.permyriad, c.min, c.max))
        .collect();
    assert_eq!(
        layers,
        [
            ("ui.chest.ruin2", 4000, 1, 3),
            ("ui.chest.ruin3", 10000, 2, 6),
            ("ui.chest.ruin4", 10000, 6, 12),
        ]
    );
}

/// 打印全部分布，人工核对用。
#[test]
#[ignore = "只在核对时跑"]
fn dump() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let book = mw_play::source_book(&items, &recipes);
    for id in items.ids() {
        let key = &items.get(id).key;
        for habitat in book.of(key).iter().filter_map(|s| s.habitat.as_ref()) {
            println!("{key}: {habitat:?}");
        }
    }
}
