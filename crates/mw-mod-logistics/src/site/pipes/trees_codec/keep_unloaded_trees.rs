//! 从 `trees_codec` 拆出：`keep_unloaded_trees`、`release_parked`、`load_trees`。

use super::*;

impl Pipes {
    /// 树因部分区块卸载而未被重扫出来时，只要已载入部分未见矛盾就原样保留。
    pub(in super::super) fn keep_unloaded_trees<C: ChestAccess>(
        &mut self,
        stale: &[usize],
        kept: &mut BTreeSet<usize>,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &C,
    ) {
        let is_end =
            |p| factory.machines.machine_at(p).is_some() || chests.is_chest_block(world, p);
        let end_alive = |end: End, pos: BlockPos| match end {
            End::Machine(id) => factory.machines.machine_at(pos) == Some(id),
            End::Chest(p, id) => p == pos && chests.chest_identity(p) == Some(id),
        };
        for &i in stale {
            if kept.contains(&i) {
                continue;
            }
            let run = &self.trees.runs[i];
            let targets = mw_logistics::tree_link::TreeLink::target_cells(&run.tree);
            let alive = std::iter::once(run.tree.source)
                .chain(targets)
                .zip(&run.ends)
                .all(|(pos, &end)| end_alive(end, pos));
            if !alive {
                continue;
            }
            if let Some(missing) =
                super::super::super::intact::tree_intact(world, conduits, &run.tree, &is_end)
            {
                kept.insert(i);
                self.nets.keep(run.head, run.tree.cells.clone(), missing);
            }
        }
    }

    /// 停放的状态里，整棵树都已载入却没人认领的，货物交还调用方。
    pub(in super::super) fn release_parked(
        &mut self,
        world: &World,
        conduits: &Conduits,
    ) -> Vec<Dropped> {
        let mut back = Vec::new();
        let cells = &self.cells;
        let unseen = |p| track::unseen(cells, world, conduits, Family::ItemPipe, p);
        self.trees.parked.retain(|key, state| {
            let loaded = [key.0]
                .iter()
                .chain(&key.1)
                .chain(key.2.iter().map(|(p, _)| p))
                .all(|&p| world.block(p).is_some());
            if loaded && key.2.iter().any(|(p, _)| unseen(*p)) {
                return true;
            }
            if loaded {
                back.push(dropped(key.0, state));
            }
            !loaded
        });
        back.retain(|d| !d.items.is_empty());
        back
    }

    /// 须在区块加载之前调用。读出的状态先停放，树出现时按身份取走。
    pub fn load_trees(
        &mut self,
        bytes: &[u8],
        id: impl Fn(&str) -> Option<u32>,
    ) -> Result<(), String> {
        if !self.trees.runs.is_empty() {
            return Err("活动分叉管网不能重复载入".into());
        }
        let mut r = Reader::new(bytes);
        if r.u32()? != VERSION {
            return Err("不支持的分叉管网存档版本".into());
        }
        let mut parked = BTreeMap::new();
        for _ in 0..r.u32()? {
            let source = r.pos()?;
            let mut targets = Vec::new();
            for _ in 0..r.u32()? {
                targets.push(r.pos()?);
            }
            let mut cells = Vec::new();
            for _ in 0..r.u32()? {
                cells.push((r.pos()?, r.u8()?));
            }
            parked.insert((source, targets, cells), get_state(&mut r, &id)?);
        }
        if !r.is_empty() {
            return Err("分叉管网存档有多余字节".into());
        }
        self.trees.parked = parked;
        Ok(())
    }
}
