//! 聚落与地表建筑共用的场地判定。验收整片占地和外侧护岸，不能只看中心。

use super::{Mountains, SurfaceMode};
use mw_world::Coord;

const BUFFER: Coord = 3;
const MAX_RELIEF: Coord = 8;

impl Mountains {
    /// 基础模式只保留岩土和水。旧地形定义默认不允许新增村庄。
    pub fn permits_settlements(&self) -> bool {
        self.settlements && self.surface_mode != SurfaceMode::Basic
    }

    /// 检查半径以内的方形占地以及三格外缘。返回挖填深度均不超过四格的台基高程。
    pub fn foundation(&self, x: Coord, z: Coord, radius: Coord) -> Option<Coord> {
        if !(0..=64).contains(&radius) {
            return None;
        }
        let r = radius + BUFFER;
        let (mut low, mut high) = (Coord::MAX, Coord::MIN);
        let mut previous = vec![None; (2 * r + 1) as usize];
        for dz in -r..=r {
            let mut left = None;
            for (dx, above) in (-r..=r).zip(&mut previous) {
                let c = self.atlas.column(x.checked_add(dx)?, z.checked_add(dz)?);
                // 即使暂时露出水面的过水带也不作建筑用地。冰面同样算水域。
                if c.floodway
                    || c.river
                    || c.lake
                    || c.water.is_some()
                    || c.bed <= self.sea + 2
                    || c.bed < 9
                {
                    return None;
                }
                // 拒绝宽度仅一格的冲沟和断崖，防止平整时堵住天然泄水口。
                if [left, *above]
                    .into_iter()
                    .flatten()
                    .any(|h| c.bed.abs_diff(h) > 2)
                {
                    return None;
                }
                *above = Some(c.bed);
                left = Some(c.bed);
                low = low.min(c.bed);
                high = high.max(c.bed);
                if high - low > MAX_RELIEF {
                    return None;
                }
            }
        }
        Some(low + (high - low + 1) / 2)
    }
}
