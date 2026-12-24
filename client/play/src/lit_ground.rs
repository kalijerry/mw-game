//! 光照叠加要标的地面：脚下附近、能站东西、方块光落在给定范围里的空格。只读。

use crate::game::VoxelGame;
use mw_player::CellVec;
use mw_world::{BlockPos, BlockRegistry};

/// 水平方向扫多远。
const REACH: i32 = 16;
/// 脚下往下、往上各扫几格。
const DOWN: i32 = 8;
const UP: i32 = 6;

impl VoxelGame {
    /// `feet` 附近方块光在 `min..=max` 的可站立空格：下面是不透明实心块，
    /// 自己和头顶都不是实心块，自己不是液体。没载入的格子跳过。
    pub fn lit_ground(&self, feet: CellVec, min: u8, max: u8) -> Vec<CellVec> {
        let reg = self.registry();
        let block = |x, y, z| self.block(BlockPos::new(x, y, z));
        let mut out = Vec::new();
        for dx in -REACH..=REACH {
            for dz in -REACH..=REACH {
                let (x, z) = (feet.x + i64::from(dx), feet.z + i64::from(dz));
                for dy in -DOWN..=UP {
                    let y = feet.y + i64::from(dy);
                    let cell = CellVec::new(x, y, z);
                    let open =
                        block(x, y, z).is_some_and(|id| !reg.is_solid(id) && !reg.is_liquid(id));
                    if open
                        && block(x, y - 1, z)
                            .is_some_and(|id| reg.is_solid(id) && reg.is_opaque(id))
                        && block(x, y + 1, z).is_some_and(|id| !reg.is_solid(id))
                        && self
                            .light_at(cell)
                            .is_some_and(|l| (min..=max).contains(&l.block))
                    {
                        out.push(cell);
                    }
                }
            }
        }
        out
    }
}
