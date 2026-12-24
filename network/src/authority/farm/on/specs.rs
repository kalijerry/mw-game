//! 农耕方块在宿主规则表里的破坏规格与实心属性，以及存档方块表的补登记。

use crate::authority::block_table::BlockTable;
use mw_mod_farm::host::{
    broken_yield, sapling_blocks, BERRY_BUSH, BERRY_BUSH_PICKED, CROP_STICK, CROP_STICK_BLOCK,
    FARMLAND_BLOCK, FIBER_GRASS, FIBER_GRASS_CUT, FIELD_CROPS,
};
use mw_mod_player::Op;
use mw_mod_terrain::BreakSpec;

/// 清单里的农耕包标识，对应 `mw_mod_farm::MANIFEST`。
pub(in crate::authority) const FARM_PACK: &str = mw_mod_farm::MANIFEST.id;

fn spec(name: &str, hardness_ms: u32, drops: &[(&str, u32)]) -> BreakSpec {
    BreakSpec {
        name: name.to_owned(),
        hardness_ms,
        tool: None,
        min_tier: 0,
        drops: drops.iter().map(|&(k, n)| (k.to_owned(), n)).collect(),
        container: None,
    }
}

/// 与单机的拆除掉落一致：耕地掉泥土，成熟（阶段 4）作物掉收获物 2 与种子 2，其余掉种子 1。
/// 耕地之外都不挡身体和视线（和客户端登记一致），瞄准靠“可点选”。
pub(in crate::authority) fn apply_specs(table: &mut BlockTable) {
    table.override_block(
        FARMLAND_BLOCK,
        spec(FARMLAND_BLOCK, 600, &[("dirt", 1)]),
        true,
    );
    table.override_block(
        CROP_STICK_BLOCK,
        spec(CROP_STICK_BLOCK, 0, &[(CROP_STICK, 1)]),
        false,
    );
    // 打掉野生植物只掉结着的东西；要种子得用移栽铲。
    for name in [BERRY_BUSH, BERRY_BUSH_PICKED, FIBER_GRASS, FIBER_GRASS_CUT] {
        let drops: Vec<_> = broken_yield(name).into_iter().collect();
        table.override_block(name, spec(name, 0, &drops), false);
    }
    for crop in &FIELD_CROPS {
        for (i, name) in crop.blocks.iter().enumerate() {
            let drops: &[(&str, u32)] = if i == 3 {
                &[(crop.produce, 2), (crop.seed, 2)]
            } else {
                &[(crop.seed, 1)]
            };
            table.override_block(name, spec(name, 0, drops), false);
        }
    }
    for name in sapling_blocks() {
        let item = name.strip_prefix("base:").unwrap_or(name);
        table.override_block(name, spec(name, 0, &[(item, 1)]), false);
    }
}

/// 开垦一格锄头磨掉 1 点耐久；创造模式不磨。
pub(super) fn hoe_wear(creative: bool) -> Vec<Op> {
    if creative {
        Vec::new()
    } else {
        vec![Op::WearHeld { amount: 1 }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::block_table::WalkBoxes;
    use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World};

    #[test]
    fn plants_can_be_walked_through_but_still_aimed_at() {
        let mut registry = Registry::new();
        mw_worldgen::Palette::register(&mut registry).unwrap();
        mw_mod_farm::host::register_blocks(&mut registry).unwrap();
        let names: Vec<String> = (0..registry.len())
            .map(|i| {
                registry
                    .def(mw_world::BlockId(i as u32))
                    .unwrap()
                    .name
                    .clone()
            })
            .collect();
        let mut table = BlockTable::build(&names, &Default::default()).unwrap();
        apply_specs(&mut table);

        let mut plants = vec![CROP_STICK_BLOCK, BERRY_BUSH, BERRY_BUSH_PICKED];
        plants.extend([FIBER_GRASS, FIBER_GRASS_CUT]);
        plants.extend(FIELD_CROPS.iter().flat_map(|c| c.blocks));
        plants.extend(sapling_blocks());
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
        let pos = BlockPos::new(1, 1, 1);
        for name in plants {
            let id = table.id(name).expect(name);
            world.set_block(pos, id);
            let walk = table.walk_boxes(&world, pos);
            assert!(matches!(walk, WalkBoxes::Empty), "{name} 挡身体");
            assert!(!table.is_solid(id), "{name} 实心");
            assert!(table.sight_boxes(id).is_empty(), "{name} 挡视线");
            assert!(table.is_selectable(id), "{name} 点不中");
            assert!(table.spec(id).is_some(), "{name} 拆不掉");
        }
        let farmland = table.id(FARMLAND_BLOCK).unwrap();
        assert!(table.is_solid(farmland));
    }
}
