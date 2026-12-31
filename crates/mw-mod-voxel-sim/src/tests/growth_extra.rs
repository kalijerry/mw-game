//! 补充纯底座自然生长回归：瓜果结瓜、甘蔗/竹子/仙人掌/海带、浆果、草皮/菌丝、干旱耕地、木耳与 `farm` 共存。

use super::growth::GrowHost;
use super::*;
use crate::cells::Cells;
use crate::growth::{random_tick_cell, MAX_BAMBOO_HEIGHT, MAX_KELP_HEIGHT, MAX_STACK_SHORT};
use crate::growth_wild::tick_wild_plant;
use crate::{apply_bone_meal, PhysicsState, RANDOM_TICK_STEP_MS};
use mw_world::{BlockPos, AIR};
use std::collections::BTreeSet;

fn apply_sets(host: &mut GrowHost, sets: Vec<(Pos, mw_world::BlockId)>) {
    for (p, id) in sets {
        host.world.set_block(bp(p), id);
    }
}

#[test]
fn melon_and_pumpkin_stems_fruit_once_per_neighbor() {
    for (crop, fruit) in [("melon", "base:melon"), ("pumpkin", "base:pumpkin")] {
        let mut host = GrowHost::new();
        host.put([4, 0, 4], "base:farmland");
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            host.put([4 + dx, 0, 4 + dz], "base:dirt");
        }
        host.put([4, 1, 4], &format!("base:crop_{crop}_s4"));
        let mut grew = false;
        for step in 1..=64u64 {
            let mut cells = Cells::new(&host);
            random_tick_cell(&mut cells, BlockPos::new(4, 1, 4), 7, step, false);
            let sets = cells.into_sets();
            if !sets.is_empty() {
                apply_sets(&mut host, sets);
                grew = true;
                break;
            }
        }
        assert!(grew, "{crop} stem should fruit onto adjacent soil");
        let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        let count = dirs
            .iter()
            .filter(|(dx, dz)| host.name_at([4 + dx, 1, 4 + dz]) == Some(fruit))
            .count();
        assert_eq!(count, 1);

        // 邻格已有瓜果时，不再额外结出第二个。
        for step in 65..=128u64 {
            let mut cells = Cells::new(&host);
            random_tick_cell(&mut cells, BlockPos::new(4, 1, 4), 7, step, false);
            assert!(cells.into_sets().is_empty());
        }
    }
}

#[test]
fn sugarcane_needs_water_and_caps_at_three() {
    let mut dry = GrowHost::new();
    dry.put([4, 0, 4], "base:sand");
    dry.put([4, 1, 4], "base:crop_cane_s1");
    for step in 1..=16u64 {
        let mut cells = Cells::new(&dry);
        random_tick_cell(&mut cells, BlockPos::new(4, 1, 4), 3, step, true);
        assert!(cells.into_sets().is_empty());
    }

    let mut wet = GrowHost::new();
    wet.put([4, 0, 4], "base:sand");
    wet.world.set_block(bp([5, 0, 4]), wet.water);
    wet.put([4, 1, 4], "base:crop_cane_s1");
    for y in 1..=MAX_STACK_SHORT {
        let mut cells = Cells::new(&wet);
        random_tick_cell(&mut cells, BlockPos::new(4, coord(y), 4), 3, 5, true);
        let sets = cells.into_sets();
        apply_sets(&mut wet, sets);
    }
    assert_eq!(wet.name_at([4, 2, 4]), Some("base:crop_cane_s4"));
    assert_eq!(wet.name_at([4, 3, 4]), Some("base:crop_cane_s4"));
    assert_eq!(wet.name_at([4, 4, 4]), Some("base:air"));
}

#[test]
fn bamboo_cactus_and_kelp_respect_growth_conditions_and_caps() {
    let mut host = GrowHost::new();
    for y in 1..=MAX_BAMBOO_HEIGHT {
        host.put([2, coord(y), 2], "base:crop_bamboo_s4");
    }
    let mut cells = Cells::new(&host);
    random_tick_cell(
        &mut cells,
        BlockPos::new(2, coord(MAX_BAMBOO_HEIGHT), 2),
        1,
        1,
        true,
    );
    assert!(cells.into_sets().is_empty());

    // 仙人掌上方四邻被阻挡时不向上生长。
    host.put([6, 0, 6], "base:sand");
    host.put([6, 1, 6], "base:cactus");
    host.put([7, 2, 6], "base:stone");
    let mut cells = Cells::new(&host);
    tick_wild_plant(&mut cells, BlockPos::new(6, 1, 6), "base:cactus", 0);
    assert!(cells.into_sets().is_empty());
    host.world.set_block(bp([7, 2, 6]), AIR);
    let mut cells = Cells::new(&host);
    tick_wild_plant(&mut cells, BlockPos::new(6, 1, 6), "base:cactus", 0);
    assert_eq!(cells.into_sets(), vec![([6, 2, 6], host.id("base:cactus"))]);

    // 海带骨粉催熟不得突破 MAX_KELP_HEIGHT（16 格）上限。
    for y in 0..(MAX_KELP_HEIGHT + 2) {
        host.world.set_block(bp([9, coord(y), 9]), host.water);
    }
    for y in 0..MAX_KELP_HEIGHT {
        host.put([9, coord(y), 9], "base:flora_kelp");
    }
    assert!(apply_bone_meal(&host, [9, 0, 9], 5, 1).is_none());
    assert!(apply_bone_meal(&host, [9, coord(MAX_KELP_HEIGHT - 1), 9], 5, 1).is_none());

    // 未满上限的海带施用骨粉会正常在水中长高 2 格。
    host.world.set_block(bp([9, 15, 9]), host.water);
    host.world.set_block(bp([9, 14, 9]), host.water);
    let sets = apply_bone_meal(&host, [9, 13, 9], 5, 1).unwrap();
    assert_eq!(sets.len(), 2);
}

#[test]
fn surface_spread_decay_farmland_dry_and_wild_plants_work() {
    let mut host = GrowHost::new();
    // 被不透明实心方块压住的草方块与菌丝退化为泥土。
    host.put([2, 0, 2], "base:grass");
    host.put([2, 1, 2], "base:stone");
    host.put([4, 0, 4], "base:mycelium");
    host.put([4, 1, 4], "base:stone");
    let mut cells = Cells::new(&host);
    random_tick_cell(&mut cells, BlockPos::new(2, 0, 2), 1, 1, true);
    random_tick_cell(&mut cells, BlockPos::new(4, 0, 4), 1, 1, true);
    let sets = cells.into_sets();
    apply_sets(&mut host, sets);
    assert_eq!(host.name_at([2, 0, 2]), Some("base:dirt"));
    assert_eq!(host.name_at([4, 0, 4]), Some("base:dirt"));

    // 露天菌丝向邻近泥土蔓延。
    host.put([6, 0, 6], "base:mycelium");
    host.put([7, 0, 6], "base:dirt");
    let mut spread = false;
    for step in 1..=32u64 {
        let mut cells = Cells::new(&host);
        random_tick_cell(&mut cells, BlockPos::new(6, 0, 6), 2, step, true);
        if cells
            .into_sets()
            .iter()
            .any(|(p, b)| *p == [7, 0, 6] && *b == host.id("base:mycelium"))
        {
            spread = true;
            break;
        }
    }
    assert!(spread, "mycelium should spread to adjacent dirt");

    // 干旱空耕地在非 farm 托管下退化回泥土，farm 托管下跳过。
    host.put([10, 0, 10], "base:farmland");
    let mut skipped = false;
    for step in 1..=32u64 {
        let mut cells = Cells::new(&host);
        random_tick_cell(&mut cells, BlockPos::new(10, 0, 10), 1, step, true);
        assert!(cells.into_sets().is_empty());
        skipped = true;
    }
    assert!(skipped);
    let mut dried = false;
    for step in 1..=64u64 {
        let mut cells = Cells::new(&host);
        random_tick_cell(&mut cells, BlockPos::new(10, 0, 10), 1, step, false);
        if !cells.into_sets().is_empty() {
            dried = true;
            break;
        }
    }
    assert!(dried, "unhydrated empty farmland should dry back to dirt");

    // 甜浆果丛恢复与树干木耳沿原木蔓延。
    host.put([12, 0, 12], "base:wild_berry_bush_picked");
    let mut regrew = false;
    for roll in 0..8u64 {
        let mut cells = Cells::new(&host);
        tick_wild_plant(
            &mut cells,
            BlockPos::new(12, 0, 12),
            "base:wild_berry_bush_picked",
            roll,
        );
        if !cells.into_sets().is_empty() {
            regrew = true;
            break;
        }
    }
    assert!(regrew);

    // 仅在 -x 侧邻格放置原木，同时验证修复后的方向选择可覆盖全部四个方向。
    host.put([11, 2, 4], "base:log");
    host.put([12, 2, 5], "base:trunk_fungus");
    let mut spread_fungus = false;
    for step in 1..=64u64 {
        let mut cells = Cells::new(&host);
        random_tick_cell(&mut cells, BlockPos::new(12, 2, 5), 5, step, true);
        if cells
            .into_sets()
            .iter()
            .any(|(p, b)| *p == [11, 2, 5] && *b == host.id("base:trunk_fungus"))
        {
            spread_fungus = true;
            break;
        }
    }
    assert!(spread_fungus, "trunk fungus should spread adjacent to log");
}

#[test]
fn skip_managed_keeps_wheat_still_while_advancing_composter_and_cane() {
    let mut host = GrowHost::new();
    host.put([1, 0, 1], "base:farmland");
    host.put([1, 1, 1], "base:crop_wheat_s1");
    host.world.set_block(bp([2, 0, 1]), host.water);
    host.put([4, 0, 1], "base:sand");
    host.world.set_block(bp([5, 0, 1]), host.water);
    host.put([4, 1, 1], "base:crop_cane_s1");
    host.put([3, 0, 3], crate::COMPOSTER_BLOCK);

    let mut state = PhysicsState::new();
    state.set_random_seed(11);
    state.set_random_tick_speed(64);
    state
        .composters_mut()
        .set_level([3, 0, 3], crate::COMPOSTER_FULL);
    let loaded = vec![[0, 0, 0]];
    let active: BTreeSet<Pos> = [[0, 0, 0]].into_iter().collect();
    for i in 1..=200u64 {
        let sets = state.advance_random_ticks(
            &host,
            i * RANDOM_TICK_STEP_MS,
            Some(&active),
            &loaded,
            true,
        );
        apply_sets(&mut host, sets);
    }
    assert_eq!(host.name_at([1, 1, 1]), Some("base:crop_wheat_s1"));
    assert_eq!(host.name_at([4, 2, 1]), Some("base:crop_cane_s4"));
    assert_eq!(state.composter_level([3, 0, 3]), crate::COMPOSTER_READY);
}
