//! 成形后整台当一台机器的多方块：每一格都通到控制器，外观换成 `_whole`（见 [`mw_world::glow`]）。
//!
//! 管哪些结构只看方块表：控制器登记了 `_whole` 变体的就归这里。机壳上任意一格都能接电缆、管道和接口，
//! 散了就各归各、换回本名。站点不改世界，要换的方块由宿主写进去。

use crate::FactoryState;
use mw_machine::Factory;
use mw_mod_structure::{Facing, StructureSite};
use mw_world::glow::{base_name, whole_of, WHOLE_SUFFIX};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, AIR};
use std::collections::BTreeMap;

/// 一种方块和它成形后的样子。
#[derive(Clone)]
struct Looks {
    base: BlockId,
    /// 按朝向排，外壳只有一个。
    whole: Vec<BlockId>,
}

/// 当前成形的整台设备。
#[derive(Default)]
pub struct Wholes {
    /// 本名和各变体都查得到。
    looks: BTreeMap<BlockId, Looks>,
    /// 控制器到它其余各格。
    formed: BTreeMap<BlockPos, Vec<BlockPos>>,
    /// 还没写进世界的外观：成形的记朝向，散了的为空。
    todo: BTreeMap<BlockPos, Option<usize>>,
    /// 上次看到的成形变化次数。
    seen: Option<u64>,
}

impl Wholes {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        let mut looks = BTreeMap::new();
        for i in 0..blocks.len() as u32 {
            let name = blocks.def(BlockId(i)).map_or("", |d| d.name.as_str());
            if !name.ends_with(WHOLE_SUFFIX) {
                continue;
            }
            let Some(base) = blocks.lookup(base_name(name)) else {
                continue;
            };
            let whole = whole_of(blocks, base_name(name));
            let own = Looks {
                base,
                whole: whole.clone(),
            };
            looks.extend(whole.into_iter().chain([base]).map(|id| (id, own.clone())));
        }
        Self {
            looks,
            ..Self::default()
        }
    }

    /// 成形情况变过才重认：新成形的连成一台，散了的拆开。`world` 能读到没载入的格子最后的样子。
    pub(crate) fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        structures: &StructureSite,
    ) {
        if self.looks.is_empty() || self.seen == Some(structures.changes()) {
            return;
        }
        self.seen = Some(structures.changes());
        let mut old = std::mem::take(&mut self.formed);
        for pos in structures.controllers() {
            let ours = world
                .block(pos)
                .is_some_and(|b| self.looks.contains_key(&b));
            let Some(info) = ours.then(|| structures.formed_info(pos)).flatten() else {
                continue;
            };
            let turn = Facing::ALL.iter().position(|&f| f == info.facing);
            self.todo.extend(info.cells.iter().map(|&p| (p, turn)));
            let cells: Vec<_> = info.cells.into_iter().filter(|&p| p != pos).collect();
            // 换了朝向重新成形的，先松开原来那些格。
            for p in old.remove(&pos).into_iter().flatten() {
                if cells.binary_search(&p).is_err() {
                    self.todo.entry(p).or_insert(None);
                }
            }
            let others: Vec<_> = cells.iter().map(|&p| (p, AIR)).collect();
            factory.join_bodies(pos, &others);
            self.formed.insert(pos, cells);
        }
        for (pos, cells) in old {
            factory.join_bodies(pos, &[]);
            for p in cells.into_iter().chain([pos]) {
                self.todo.entry(p).or_insert(None);
            }
        }
    }

    /// 该换的外观。每次都和世界对一遍，写成了才划掉；没载入的格子等它回来。
    pub(crate) fn edits(&mut self, world: &World) -> Vec<(BlockPos, BlockId)> {
        let mut out = Vec::new();
        let looks = &self.looks;
        self.todo.retain(|&pos, turn| {
            let Some(block) = world.block(pos) else {
                return true;
            };
            let Some(own) = looks.get(&block) else {
                return false;
            };
            let want = turn.map_or(own.base, |t| own.whole[t % own.whole.len()]);
            if block != want {
                out.push((pos, want));
            }
            block != want
        });
        out
    }
}

impl FactoryState {
    /// `at` 这一格所属整台设备的控制器；不是成形的整台就原样返回。
    pub fn whole_home(&self, at: BlockPos) -> BlockPos {
        self.industry.shop.factory.machines.home(at)
    }
}
