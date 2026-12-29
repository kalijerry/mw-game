//! 从 `site` 拆出：`hall_cells`、`has_hall`、`formed_info` 等。

use super::*;

impl StructureSite {
    /// 控制器外面配套厂房的逐格图，已按设备的朝向摆好，不含设备自己的格子；
    /// 要挖空的格子写空气。设备没有配套厂房、方块表缺它的方块时返回 `None`。
    pub fn hall_cells(
        &self,
        pos: BlockPos,
        blocks: &dyn BlockRegistry,
    ) -> Option<Vec<(BlockPos, BlockId)>> {
        let blueprint = self.0.blueprint_of(pos)?;
        let facing = match self.0.state(pos)? {
            Check::Formed(f) => f.facing,
            Check::Broken(r) => r.facing,
        };
        let device: BTreeSet<[i32; 3]> = blueprint.cells.iter().map(|c| c.at).collect();
        hall_cells(&blueprint.id)?
            .into_iter()
            .filter(|(at, _)| *at != [0; 3] && !device.contains(at))
            .map(|(at, block)| {
                let id = block.map_or(Some(AIR), |name| blocks.lookup(name))?;
                Some((pos.offset(facing.rotate(at)), id))
            })
            .collect()
    }

    /// 这种控制器外面有没有配套厂房可搭。
    pub fn has_hall(&self, controller: BlockId) -> bool {
        let blueprint = self.0.blueprint_by(controller);
        blueprint.is_some_and(|b| hall_cells(&b.id).is_some())
    }

    /// 指定控制器当前成形的结构：段数与端口位置；未成形返回 `None`。
    pub fn formed_info(&self, pos: BlockPos) -> Option<Formed> {
        match self.0.state(pos) {
            Some(Check::Formed(f)) => Some(f.clone()),
            _ => None,
        }
    }

    /// 指定控制器当前成形结构的带编号口位 `(pos, kind, index)`；未成形返回 `None`。
    /// 经 [`Self::view`] 读取，区块卸载后仍保留已成形的口位。
    pub fn formed_ports(
        &self,
        pos: BlockPos,
        world: &World,
    ) -> Option<Vec<(BlockPos, mw_structure::PortKind, u8)>> {
        let bp = self.0.blueprint_of(pos)?;
        let Check::Formed(f) = self.0.state(pos)? else {
            return None;
        };
        let seen = self.view(world);
        Some(bp.port_slots(pos, f.facing, f.segments, &seen))
    }

    /// 指定控制器未成形时的缺错报告；已成形或未跟踪返回 `None`。
    pub fn report(&self, pos: BlockPos) -> Option<&mw_structure::Report> {
        match self.0.state(pos) {
            Some(Check::Broken(r)) => Some(r),
            _ => None,
        }
    }

    /// 指定控制器当前跟踪的蓝图编号。
    pub fn blueprint_id(&self, pos: BlockPos) -> Option<&str> {
        Some(&self.0.blueprint_of(pos)?.id)
    }

    /// 跟踪着的全部控制器位置，成形与否都在内。
    pub fn controllers(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.0.controllers()
    }

    /// 成形结构的朝向；不拷贝它的格子清单，巨构用这个。
    pub fn formed_facing(&self, pos: BlockPos) -> Option<mw_structure::Facing> {
        match self.0.state(pos) {
            Some(Check::Formed(f)) => Some(f.facing),
            _ => None,
        }
    }

    /// 按某张蓝图跟踪着的控制器：位置、朝向、是否成形。没成形时朝向取最接近成形的那个。
    pub fn tracked_of<'a>(
        &'a self,
        id: &'a str,
    ) -> impl Iterator<Item = (BlockPos, mw_structure::Facing, bool)> + 'a {
        self.0.controllers().filter_map(move |pos| {
            if self.0.blueprint_of(pos)?.id != id {
                return None;
            }
            match self.0.state(pos)? {
                Check::Formed(f) => Some((pos, f.facing, true)),
                Check::Broken(r) => Some((pos, r.facing, false)),
            }
        })
    }

    /// 当前成形的全部结构：控制器位置与它占的全部格。宿主拿它登记整体模型。
    pub fn formed_cells(&self) -> Vec<(BlockPos, Vec<BlockPos>)> {
        self.0
            .controllers()
            .filter_map(|p| self.formed_info(p).map(|f| (p, f.cells)))
            .collect()
    }

    /// 成形情况的变化次数，只增不减：值没变就说明控制器没有增减、成形结果也没变。
    pub fn changes(&self) -> u64 {
        self.0.changes()
    }

    /// 已跑过的结构检查次数，只增不减，供性能核对。判断有没有变化请用 [`Self::changes`]。
    pub fn checks_run(&self) -> u64 {
        self.0.checks_run()
    }

    /// 本索引不独立持有任何方块，因此 blocks 为零。
    pub fn snapshot(&self) -> StructureSnapshot {
        StructureSnapshot {
            formed: self.0.formed_count(),
            tracked: self.0.tracked_count(),
            checks_run: self.0.checks_run(),
            blocks: 0,
        }
    }
}
