//! 在宿主一侧拍快照。只读工厂状态与世界；存档域走和正常保存相同的编码。

use crate::snapshot::{BlockInfo, ChestSnap, ChunkRuns, Slot, Snapshot};
use mw_factory_host::{ChestSource, FactoryState, SourceSlot};
use mw_items::ItemId;
use mw_mod_logistics::site::Containers;
use mw_runtime::{PackPlan, StateStore, StoreError};
use mw_world::{
    BlockId, BlockPos, BlockRegistry, ChunkPos, LocalPos, Registry, World, CHUNK_SIZE,
};
use std::collections::{BTreeMap, BTreeSet};

/// 拍快照需要宿主提供的东西。
pub struct Capture<'a> {
    /// 运行中的工厂状态（保存存档域要可变借用，不改玩法状态）。
    pub state: &'a mut FactoryState,
    /// 工厂读取的世界。
    pub world: &'a World,
    /// 宿主的方块表。
    pub registry: &'a Registry,
    /// 装配计划，决定预演端的物品与配方表。
    pub plan: &'a PackPlan,
    /// 世界种子。
    pub seed: i64,
    /// 宿主的箱子。
    pub chests: &'a dyn ChestSource,
}

/// 把存档域收进内存。
#[derive(Default)]
pub(crate) struct Domains(pub(crate) BTreeMap<String, Vec<u8>>);

impl StateStore for Domains {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

/// 一个区块内按固定顺序的全部格子。
pub(crate) fn cells() -> impl Iterator<Item = LocalPos> {
    let n = CHUNK_SIZE as u8;
    (0..n).flat_map(move |y| (0..n).flat_map(move |z| (0..n).map(move |x| LocalPos::new(x, y, z))))
}

/// 拍一份快照。存档域保存失败时整份作废。
pub fn capture(c: Capture<'_>) -> Result<Snapshot, String> {
    let mut domains = Domains::default();
    let failed = c.state.save_domains(&mut domains);
    if !failed.is_empty() {
        return Err(format!("工厂状态保存失败：{}", failed.join("；")));
    }
    let containers = Containers::new(c.registry, 64);
    let factory = c
        .state
        .factory_chunks(c.world, &|id| containers.is_container_block(id));
    let mut wanted = BTreeSet::new();
    for p in &factory {
        // 带上六个邻块：多方块结构的外壳可能伸到不含工厂方块的区块里。
        for (x, y, z) in [
            (0, 0, 0),
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            wanted.insert(ChunkPos::new(p.x + x, p.y + y, p.z + z));
        }
    }
    let mut chunks = Vec::new();
    let mut chests = Vec::new();
    for pos in wanted {
        let Some(chunk) = c.world.chunk(pos) else {
            continue;
        };
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for local in cells() {
            let id = chunk.get(local);
            match runs.last_mut() {
                Some((last, n)) if *last == id.0 => *n += 1,
                _ => runs.push((id.0, 1)),
            }
            if containers.is_container_block(id) {
                let at = BlockPos::new(
                    pos.x * CHUNK_SIZE + i32::from(local.x),
                    pos.y * CHUNK_SIZE + i32::from(local.y),
                    pos.z * CHUNK_SIZE + i32::from(local.z),
                );
                chests.extend(chest(c.state, c.chests, [at.x, at.y, at.z]));
            }
        }
        chunks.push(ChunkRuns { pos, runs });
    }
    let mut blocks = Vec::new();
    while let Some(def) = c.registry.def(BlockId(blocks.len() as u32)) {
        blocks.push(BlockInfo {
            name: def.name.clone(),
            solid: def.solid,
            opaque: def.opaque,
        });
    }
    Ok(Snapshot {
        seed: c.seed,
        clock_ms: c.state.industry.now_ms(),
        packs: c.plan.ordered.iter().map(|m| m.id.to_owned()).collect(),
        blocks,
        chunks,
        domains: domains.0.into_iter().collect(),
        chests,
    })
}

fn chest(state: &FactoryState, source: &dyn ChestSource, pos: [i32; 3]) -> Option<ChestSnap> {
    let items = state.industry.items();
    let slots = source
        .slots(pos)?
        .into_iter()
        .map(|s| match s {
            None => Slot::Empty,
            Some(SourceSlot::Plain(id, n)) if (id as usize) < items.len() => {
                Slot::Stack(items.get(ItemId(id)).key.clone(), n)
            }
            Some(_) => Slot::Fixed,
        })
        .collect();
    Some(ChestSnap {
        pos,
        cap: source.slot_cap(pos),
        slots,
    })
}
