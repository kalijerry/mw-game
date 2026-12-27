//! 经本地服务器搭样板厂房：同一份 [`Sample`] 数据，走服务端的布景接口。

use super::Sample;
use anyhow::{ensure, Context, Result};
use mw_network::authority::Scene;
use mw_world::{BlockPos, Coord};

/// 服务端一拍的游戏毫秒数。
const BEAT_MS: u64 = 50;

fn arr(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

impl Sample {
    fn spot(&self, cell: super::Cell) -> [Coord; 3] {
        arr(self.at(cell))
    }

    fn lay(&self, scene: &mut Scene<'_>) -> Result<()> {
        let print = self.print();
        for (at, name) in print.layout() {
            scene.put(self.spot(at), name)?;
        }
        scene.put(self.spot(print.terminal), print.terminal_block)?;
        for &(at, name) in self.parts {
            scene.put(self.spot(at), name)?;
        }
        for &(from, to, name) in self.yard {
            for x in from[0]..=to[0] {
                for y in from[1]..=to[1] {
                    for z in from[2]..=to[2] {
                        scene.put(self.spot([x, y, z]), name)?;
                    }
                }
            }
        }
        for &(at, vehicle) in self.parked {
            park_named(scene, self.at(at), vehicle)?;
        }
        Ok(())
    }

    /// 同 [`Self::stage`]，整座厂房连同厂外设备沿 `x`、`z` 挪 `by` 格。
    pub fn stage_at(&self, scene: &mut Scene<'_>, by: [i32; 2]) -> Result<()> {
        let origin = crate::off(self.origin, [by[0], 0, by[1]]);
        Sample { origin, ..*self }.stage(scene)
    }

    /// 搭好厂房，备料，推进到出成品；没出成品时报错。
    pub fn stage(&self, scene: &mut Scene<'_>) -> Result<()> {
        scene.load(self.spot([0, 0, 0]), self.spot(self.print().last))?;
        self.lay(scene)?;
        scene.beats(2)?;
        for &(from, to) in self.arrows {
            scene.arrow(self.spot(from), self.spot(to))?;
        }
        for &(at, key, n) in self.goods {
            scene.stock(self.spot(at), key, n)?;
        }
        for &(at, key, ml) in self.fluids {
            scene.pour(self.spot(at), key, ml)?;
        }
        scene.beats((self.warm_ms / BEAT_MS) as usize)?;
        let made = scene.count(self.spot(self.product.0), self.product.1)?;
        ensure!(made > 0, "{}没有产出成品", self.name);
        Ok(())
    }
}

/// 照图纸摆一辆整车，图纸原点落在 `at`。
pub(crate) fn park(
    scene: &mut Scene<'_>,
    at: BlockPos,
    plan: &mw_vehicle_plan::Plan,
) -> Result<()> {
    for (cell, name) in plan.cells() {
        let pos = arr(at.offset(cell));
        // 图纸的车头在北，驾驶座的正面要朝南；不分朝向的方块照原名放。
        if scene.put(pos, &format!("{name}:south")).is_err() {
            scene.put(pos, name)?;
        }
    }
    Ok(())
}

/// 按图纸名摆一辆整车。
pub fn park_named(scene: &mut Scene<'_>, at: BlockPos, name: &str) -> Result<()> {
    let plan = mw_vehicle_plan::plan(name);
    park(
        scene,
        at,
        &plan.with_context(|| format!("没有载具图纸 {name}"))?,
    )
}
