//! 建筑方块扩展尾部分发器。
//!
//! 后续建筑与建材子单统一在这里按固定顺序幂等尾追加方块，
//! 避免多个并行子单直接修改宿主注册表入口而发生写冲突，并确保既有 `BlockId` 零偏移。

use mw_world::{BlockId, Registry};

/// 尾追加全部底座建筑扩展方块，返回本次新增的编号。
///
/// 按固定顺序幂等尾追加各建材扩展模块，确保既有纯底座方块表顺序与编号零偏移。
pub fn register_building_extensions(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    crate::building_colors::register_building_colors(reg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, BlockRegistry};

    fn pure_base_registry() -> Registry {
        let mut reg = Registry::new();
        // 不引入 mw-worldgen；先放一个占位地形方块模拟调色板基座。
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        crate::blocks::register_basic_blocks(&mut reg).unwrap();
        crate::doors::register_door_blocks(&mut reg).unwrap();
        crate::bed::register_bed_block(&mut reg).unwrap();
        crate::charge::register_charge_blocks(&mut reg).unwrap();
        crate::hopper::register_hopper_blocks(&mut reg).unwrap();
        crate::crafter::register_crafter_block(&mut reg).unwrap();
        crate::construction::register_construction_blocks(&mut reg).unwrap();
        crate::rail::register_rail_blocks(&mut reg).unwrap();
        crate::campfire::register_campfire_blocks(&mut reg).unwrap();
        crate::casting_bed::register_casting_blocks(&mut reg).unwrap();
        crate::enchant::register_enchant_blocks(&mut reg).unwrap();
        crate::mainline_blocks::register_mainline_blocks(&mut reg).unwrap();
        crate::utility_blocks::register_utility_blocks(&mut reg).unwrap();
        crate::omni::register_omni_block(&mut reg).unwrap();
        crate::emitter::register_emitter_blocks(&mut reg).unwrap();
        crate::cartography::register_cartography_blocks(&mut reg).unwrap();
        crate::brewing::register_brewing_blocks(&mut reg).unwrap();
        crate::farming_blocks::register_farming_blocks(&mut reg).unwrap();
        crate::camping::register_camping_tail(&mut reg).unwrap();
        crate::jukebox::register_jukebox_block(&mut reg).unwrap();
        crate::storage_blocks::register_storage_blocks(&mut reg).unwrap();
        crate::copper_golem::register_copper_golem_blocks(&mut reg).unwrap();
        reg
    }

    fn snapshot(reg: &Registry) -> Vec<(BlockId, String)> {
        (0..reg.len())
            .map(|i| {
                let id = BlockId(i as u32);
                let name = reg.def(id).expect("contiguous block id").name.clone();
                (id, name)
            })
            .collect()
    }

    #[test]
    fn register_building_extensions_preserves_existing_block_ids_and_order() {
        let mut reg = pure_base_registry();
        let before = snapshot(&reg);

        let first = register_building_extensions(&mut reg).unwrap();
        let second = register_building_extensions(&mut reg).unwrap();
        let after = snapshot(&reg);

        assert_eq!(first.len(), 57);
        assert!(second.is_empty());
        assert!(!before.is_empty());
        assert_eq!(after.len(), before.len() + first.len());
        assert_eq!(&after[..before.len()], before.as_slice());
        assert!(first.iter().all(|id| id.0 as usize >= before.len()));
        eprintln!(
            "mw_sandbox pure_base_registry block_count={} added={}",
            before.len(),
            first.len()
        );
    }
}
