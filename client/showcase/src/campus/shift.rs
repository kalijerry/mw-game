//! 把解析好的厂区整体挪位置，几座厂区才能放进同一个世界。

use super::{Plan, SIZE};
use anyhow::{ensure, Result};
use mw_world::{coord, BlockPos, Coord};

impl Plan<'_> {
    /// 沿 `x`、`z` 挪 `by` 格。方块按区块归组，所以只收区块边长的整数倍。
    pub(crate) fn shift(&mut self, by: [i32; 2]) -> Result<()> {
        let [dx, dz] = by.map(coord);
        ensure!(
            dx % SIZE == 0 && dz % SIZE == 0,
            "厂区只能按整区块挪动：{by:?}"
        );
        let moved = |p: BlockPos| BlockPos::new(p.x + dx, p.y, p.z + dz);
        self.chunks = std::mem::take(&mut self.chunks)
            .into_iter()
            .map(|([cx, cz, cy], mut cells)| {
                cells.iter_mut().for_each(|c| c.0 = moved(c.0));
                let key: [Coord; 3] = [cx + dx / SIZE, cz + dz / SIZE, cy];
                (key, cells)
            })
            .collect();
        self.late.iter_mut().for_each(|c| c.0 = moved(c.0));
        self.flow.shift(moved);
        Ok(())
    }
}
