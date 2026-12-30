//! 单次操作用的容器只读视图：只拷贝目标坐标处的箱子。
//!
//! `BaseViews` 要求视图是 `'static`，不能借用宿主状态，所以这里是只含本次所需数据的小副本。

use mw_coord::Coord;
use mw_items::ItemRegistry;
use mw_mod_containers::{Chest, Containers, ContainersRead};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 目标坐标处容器与修订的副本。没有拷贝的坐标视为没有容器、修订为 0。
pub(super) struct ChestSnap {
    disposals: mw_mod_containers::disposal::Disposals,
    items: Arc<ItemRegistry>,
    pairs: mw_mod_containers::Pairs,
    fuel_only: Arc<std::collections::BTreeSet<String>>,
    chests: BTreeMap<[Coord; 3], Chest>,
    access: BTreeMap<[Coord; 3], Arc<mw_mod_containers::Access>>,
    revs: BTreeMap<[Coord; 3], u64>,
}

impl ChestSnap {
    pub(super) fn copy(src: &Containers, cells: &[[Coord; 3]]) -> Self {
        let same: Vec<_> = cells.iter().map(|&p| (p, p)).collect();
        Self::copy_as(src, &same)
    }

    /// 同 [`Self::copy`]，每条是“真正的坐标，副本里当成哪个坐标”。
    pub(super) fn copy_as(src: &Containers, cells: &[([Coord; 3], [Coord; 3])]) -> Self {
        let mut out = Self {
            disposals: Default::default(),
            items: src.items().clone(),
            pairs: src.pairs().clone(),
            fuel_only: src.fuel_only().clone(),
            chests: BTreeMap::new(),
            access: BTreeMap::new(),
            revs: BTreeMap::new(),
        };
        for &(from, pos) in cells {
            if let Some(chest) = src.get(from) {
                out.chests.insert(pos, chest.clone());
            }
            out.disposals.set(pos, src.disposals.get(from).cloned());
            if let Some(row) = src.locks.get(from) {
                out.access.insert(pos, row.clone());
            }
            out.revs.insert(pos, src.revision(from));
        }
        out
    }
}

impl ChestSnap {
    /// 副本里 `pos` 处的熔炉按指定炉型同步输入过滤。
    pub(super) fn set_kind(&mut self, pos: [Coord; 3], kind: mw_mod_containers::FurnaceKind) {
        if let Some(chest) = self.chests.get_mut(&pos) {
            if chest.is_furnace() {
                chest.set_furnace_kind(kind);
            }
        }
    }

    /// 副本里 `pos` 处的熔炉按指定燃料倍率推进 `dt_ms` 毫秒；不是熔炉则什么也不做。
    pub(super) fn advance_at_rate(
        &mut self,
        pos: [Coord; 3],
        recipes: &mw_items::RecipeRegistry,
        dt_ms: u64,
        fuel_rate: u64,
    ) {
        if let Some(chest) = self.chests.get_mut(&pos) {
            let _ = chest.advance_furnace_at_rate(recipes, dt_ms, fuel_rate);
        }
    }

    /// 在副本里注入一个不落入世界坐标表的虚拟容器（如跨维个人绑定储物箱）。
    pub(super) fn with_virtual(&mut self, pos: [Coord; 3], chest: Chest, rev: u64) {
        self.chests.insert(pos, chest);
        self.revs.insert(pos, rev);
    }
}

impl ContainersRead for ChestSnap {
    fn disposal(&self, pos: [Coord; 3]) -> Option<&mw_mod_containers::disposal::Disposal> {
        self.disposals.get(pos)
    }

    fn access(&self, pos: [Coord; 3]) -> Option<&mw_mod_containers::Access> {
        self.access.get(&pos).map(AsRef::as_ref)
    }
    fn pairs(&self) -> Option<&mw_mod_containers::Pairs> {
        Some(&self.pairs)
    }
    fn fuel_only(&self, item: &str) -> bool {
        self.fuel_only.contains(item)
    }
    fn chest(&self, pos: [Coord; 3]) -> Option<&Chest> {
        self.chests.get(&pos)
    }

    fn rev(&self, pos: [Coord; 3]) -> u64 {
        self.revs.get(&pos).copied().unwrap_or(0)
    }

    fn max_stack(&self, item: &str) -> Option<u32> {
        let id = self.items.id(item)?;
        Some(self.items.max_stack(id))
    }
}
