//! 物理读到的世界：按存档方块编号对齐参考注册表的定义，格子取自地形快照。

use crate::authority::block_table::reference;
use crate::authority::terrain::TerrainSnapshot;
use anyhow::Result;
use mw_mod_voxel_sim::{PhysicsRead, Pos};
use mw_world::fluid_def::FluidKindDef;
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, ChunkPos, Registry};
use std::collections::BTreeMap;

enum DefSlot {
    Static(&'static BlockDef),
    Owned(u32),
}

/// 存档方块表上的方块规则。
///
/// 存档只记名称与编号，下落、流体与需支撑等属性按名称取自参考注册表；
/// 参考表里没有的名称（其他玩法包的方块）按实心处理。流体换算出的方块编号
/// 再按名称换回存档编号，存档里没有对应方块的液位视为不可流入。
pub(in crate::authority) struct PhysicsBlocks {
    reference: &'static Registry,
    defs: Vec<DefSlot>,
    owned: Vec<BlockDef>,
    ids: BTreeMap<String, BlockId>,
    water_contact_products: Vec<Option<BlockId>>,
    /// 参考编号到存档编号。
    back: BTreeMap<BlockId, BlockId>,
}

impl PhysicsBlocks {
    pub(in crate::authority) fn build(names: &[String]) -> Result<Self> {
        Self::build_with(names, None)
    }

    /// 同上，参考表里没有的名称改从 `packs` 查，载具上的机器要知道自己的真实定义。
    pub(in crate::authority) fn build_with(
        names: &[String],
        packs: Option<&'static Registry>,
    ) -> Result<Self> {
        let reference = reference()?;
        let other = |name: &str| packs?.def(packs?.lookup(name)?);
        let mut out = Self {
            reference,
            defs: Vec::with_capacity(names.len()),
            owned: Vec::new(),
            ids: BTreeMap::new(),
            water_contact_products: Vec::new(),
            back: BTreeMap::new(),
        };
        for (i, name) in names.iter().enumerate() {
            let id = BlockId(i as u32);
            out.ids.entry(name.clone()).or_insert(id);
            let known = reference.lookup(name);
            if let Some(r) = known {
                out.back.entry(r).or_insert(id);
            }
            let slot = match known.and_then(|r| reference.def(r)).or_else(|| other(name)) {
                Some(def) => DefSlot::Static(def),
                None => {
                    let idx = out.owned.len() as u32;
                    out.owned.push(BlockDef::solid(name, 1));
                    DefSlot::Owned(idx)
                }
            };
            out.defs.push(slot);
        }
        out.water_contact_products = names
            .iter()
            .map(|name| {
                let product = mw_sandbox::building_palette::harden_concrete_powder(name, true)?;
                out.ids.get(&product).copied()
            })
            .collect();
        Ok(out)
    }
}

impl BlockRegistry for PhysicsBlocks {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        match self.defs.get(id.0 as usize)? {
            DefSlot::Static(def) => Some(*def),
            DefSlot::Owned(idx) => self.owned.get(*idx as usize),
        }
    }
    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.ids.get(name).copied()
    }
    fn len(&self) -> usize {
        self.defs.len()
    }
    fn fluid_kind(&self, kind: u8) -> Option<&FluidKindDef> {
        self.reference.fluid_kind(kind)
    }
    fn fluid_block(&self, kind: u8, level: u8) -> Option<BlockId> {
        self.back
            .get(&self.reference.fluid_block(kind, level)?)
            .copied()
    }
}

/// 一次推进用的只读世界：地形快照加方块规则。
pub(in crate::authority) struct Cells<'a> {
    pub(in crate::authority) terrain: &'a TerrainSnapshot,
    pub(in crate::authority) blocks: &'a PhysicsBlocks,
}

impl mw_world::BlockAccess for Cells<'_> {
    fn block(&self, p: mw_world::BlockPos) -> Option<BlockId> {
        PhysicsRead::block(self, [p.x, p.y, p.z])
    }
}

impl PhysicsRead for Cells<'_> {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        Some(self.terrain.chunks.get(&at.chunk())?.get(at.local()))
    }
    fn registry(&self) -> &dyn BlockRegistry {
        self.blocks
    }
    fn water_contact_product(&self, block: BlockId) -> Option<BlockId> {
        self.blocks
            .water_contact_products
            .get(block.0 as usize)
            .copied()
            .flatten()
    }
    fn chunk_blocks(&self, [x, y, z]: Pos) -> Option<Vec<BlockId>> {
        let chunk = self.terrain.chunks.get(&ChunkPos::new(x, y, z))?;
        Some(chunk.present().collect())
    }
    fn each_block(&self, [x, y, z]: Pos, f: &mut dyn FnMut(usize, BlockId)) {
        let chunk = self.terrain.chunks.get(&ChunkPos::new(x, y, z));
        for (at, block) in chunk.into_iter().flat_map(|c| c.iter()) {
            f(at.index(), block);
        }
    }
}
