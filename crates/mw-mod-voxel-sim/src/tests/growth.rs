//! 随机刻、基础农耕、林木生长（含 2×2 粗干）、骨粉催熟与堆肥桶单元测试。

use super::*;
use crate::{
    apply_bone_meal, is_farmland_hydrated, trample_farmland, PhysicsState, MAX_RANDOM_TICK_CHUNKS,
    RANDOM_TICK_STEP_MS, SAPLING_SPECS,
};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, Coord, Registry, AIR};
use std::collections::BTreeSet;

pub(super) struct GrowHost {
    pub(super) world: World,
    pub(super) reg: Registry,
    pub(super) water: BlockId,
}

impl GrowHost {
    pub(super) fn new() -> Self {
        let mut reg = Registry::new();
        for name in [
            "base:stone",
            "base:dirt",
            "base:grass",
            "base:mycelium",
            "base:farmland",
            "base:sand",
            "base:moss_block",
            "base:moss_stone",
            "base:cobble",
            "base:melon",
            "base:pumpkin",
            "base:cactus",
            "base:composter",
            "base:log",
            "base:log_resin",
            "base:log_birch",
            "base:log_pine",
            "base:log_steam",
            "base:log_nut",
            "base:log_citrus",
            "base:log_maple",
            "base:log_giant",
            "base:log_fruit",
            "base:log_frost",
            "base:log_palm",
            "base:leaves",
            "base:leaves_birch",
            "base:leaves_pine",
            "base:leaves_steam",
            "base:leaves_resin",
            "base:leaves_nut",
            "base:leaves_citrus",
            "base:leaves_maple",
            "base:leaves_giant",
            "base:leaves_fruit",
            "base:leaves_frost",
            "base:leaves_palm",
        ] {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
        for name in [
            "base:grass_tuft",
            "base:tall_grass",
            "base:bloom_gold",
            "base:flower_blue",
            "base:flower_white",
            "base:flower_red",
            "base:wild_berry_bush",
            "base:wild_berry_bush_picked",
            "base:glow_berry_vine",
            "base:glow_berry_vine_lit",
            "base:cave_moss",
            "base:cave_crystal",
            "base:trunk_fungus",
            "base:trunk_fungus_large",
            "base:flora_kelp",
        ] {
            let mut d = BlockDef::solid(name, 2);
            d.solid = false;
            d.opaque = false;
            reg.register(d).unwrap();
        }
        let mut torch = BlockDef::solid("base:torch_floor", 3);
        torch.solid = false;
        torch.opaque = false;
        torch.emission = 14;
        reg.register(torch).unwrap();
        for crop in [
            "wheat", "carrot", "potato", "beet", "pumpkin", "melon", "cane", "bamboo",
        ] {
            for s in 1..=4 {
                let mut d = BlockDef::solid(&format!("base:crop_{crop}_s{s}"), 4);
                d.solid = false;
                d.opaque = false;
                reg.register(d).unwrap();
            }
        }
        for spec in SAPLING_SPECS {
            let mut d = BlockDef::solid(spec.0, 5);
            d.solid = false;
            d.opaque = false;
            reg.register(d).unwrap();
        }
        let water_kind = reg
            .register_fluid(mw_world::FluidSpec {
                name: "base:water".into(),
                texture: 10,
                class: mw_world::FluidClass::Water,
                max_flow: 7,
                tick_interval: 2,
                infinite: true,
                translucent: true,
                emission: 0,
                light_filter: 1,
            })
            .unwrap();
        let water = reg.fluid_block(water_kind, 8).unwrap();
        let mut world = World::new();
        for cz in -1..=1 {
            for cx in -1..=1 {
                world.insert_chunk(
                    ChunkPos::new(cx, -1, cz),
                    Chunk::filled(reg.lookup("base:dirt").unwrap()),
                );
                world.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::default());
                world.insert_chunk(ChunkPos::new(cx, 1, cz), Chunk::default());
            }
        }
        Self { world, reg, water }
    }

    pub(super) fn id(&self, name: &str) -> BlockId {
        self.reg
            .lookup(name)
            .unwrap_or_else(|| panic!("missing {name}"))
    }

    pub(super) fn put(&mut self, p: Pos, name: &str) {
        self.world.set_block(bp(p), self.id(name));
    }

    pub(super) fn name_at(&self, p: Pos) -> Option<&str> {
        let id = self.world.block(bp(p))?;
        self.reg.def(id).map(|d| d.name.as_str())
    }
}

impl PhysicsRead for GrowHost {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        self.world.block(bp(pos))
    }

    fn registry(&self) -> &dyn BlockRegistry {
        &self.reg
    }
}

#[test]
fn random_tick_is_deterministic_bounded_and_respects_speed_zero() {
    let mut chunks = Vec::new();
    for x in 0..100 {
        chunks.push([x as Coord, 0, 0]);
    }
    let picked = crate::pick_step_chunks(&chunks, 3);
    assert_eq!(picked.len(), MAX_RANDOM_TICK_CHUNKS);
    assert_eq!(picked, crate::pick_step_chunks(&chunks, 3));

    let s1 = crate::sample_chunk_cells(42, 7, [1, 0, -2], 3);
    let s2 = crate::sample_chunk_cells(42, 7, [1, 0, -2], 3);
    assert_eq!(s1, s2);
    assert!(crate::sample_chunk_cells(42, 7, [1, 0, -2], 0).is_empty());

    let mut host = GrowHost::new();
    host.put([0, 0, 0], "base:farmland");
    host.put([0, 1, 0], "base:crop_wheat_s1");
    host.world.set_block(bp([2, 0, 0]), host.water);
    let mut state = PhysicsState::new();
    state.set_random_seed(9);
    state.set_random_tick_speed(0);
    let loaded = vec![[0, 0, 0]];
    assert!(state
        .advance_random_ticks(&host, 5_000, None, &loaded, false)
        .is_empty());
    assert_eq!(host.name_at([0, 1, 0]), Some("base:crop_wheat_s1"));
}

#[test]
fn hydration_trampling_and_crop_growth_work_in_base() {
    let mut host = GrowHost::new();
    host.put([0, 0, 0], "base:farmland");
    host.put([0, 1, 0], "base:crop_wheat_s1");
    assert!(!is_farmland_hydrated(&host, [0, 0, 0]));
    host.world.set_block(bp([4, 0, 0]), host.water);
    assert!(is_farmland_hydrated(&host, [0, 0, 0]));
    host.world.set_block(bp([4, 0, 0]), AIR);
    host.world.set_block(bp([5, 0, 0]), host.water);
    assert!(!is_farmland_hydrated(&host, [0, 0, 0]));

    let trampled = trample_farmland(&host, [0, 0, 0]).unwrap();
    assert_eq!(
        trampled,
        vec![([0, 0, 0], host.id("base:dirt")), ([0, 1, 0], AIR)]
    );

    host.world.set_block(bp([2, 0, 0]), host.water);
    let mut state = PhysicsState::new();
    state.set_random_seed(17);
    state.set_random_tick_speed(64);
    let loaded = vec![[0, 0, 0]];
    let active: BTreeSet<Pos> = [[0, 0, 0]].into_iter().collect();
    for i in 1..=1200u64 {
        let sets = state.advance_random_ticks(
            &host,
            i * RANDOM_TICK_STEP_MS,
            Some(&active),
            &loaded,
            false,
        );
        for (p, b) in sets {
            host.world.set_block(bp(p), b);
        }
        if host.name_at([0, 1, 0]) == Some("base:crop_wheat_s4") {
            break;
        }
    }
    assert_eq!(host.name_at([0, 1, 0]), Some("base:crop_wheat_s4"));
}

#[test]
fn all_twelve_saplings_and_thick_2x2_trees_grow_and_bonemeal_works() {
    for spec in SAPLING_SPECS {
        let mut host = GrowHost::new();
        host.put([4, 0, 4], spec.0);
        let sets = apply_bone_meal(&host, [4, 0, 4], 11, 3).expect(spec.0);
        assert!(
            sets.iter().any(|(_, b)| *b == host.id(spec.1)),
            "log missing for {}",
            spec.0
        );
        assert!(
            sets.iter().any(|(_, b)| *b == host.id(spec.2)),
            "leaf missing for {}",
            spec.0
        );
    }

    let mut host = GrowHost::new();
    for dx in 0..=1 {
        for dz in 0..=1 {
            host.put([4 + dx, 0, 4 + dz], "base:sapling_giant");
        }
    }
    let sets = apply_bone_meal(&host, [4, 0, 4], 5, 1).unwrap();
    let giant_log = host.id("base:log_giant");
    for dx in 0..=1 {
        for dz in 0..=1 {
            assert!(sets.contains(&([4 + dx, 0, 4 + dz], giant_log)));
            assert!(sets.contains(&([4 + dx, 1, 4 + dz], giant_log)));
        }
    }

    host.put([1, 0, 1], "base:moss_block");
    host.put([2, 0, 1], "base:stone");
    let moss = apply_bone_meal(&host, [1, 0, 1], 3, 2).unwrap();
    assert!(moss.contains(&([2, 0, 1], host.id("base:moss_block"))));

    host.put([10, 2, 10], "base:trunk_fungus");
    let fungus = apply_bone_meal(&host, [10, 2, 10], 3, 2).unwrap();
    assert_eq!(
        fungus,
        vec![([10, 2, 10], host.id("base:trunk_fungus_large"))]
    );
}
