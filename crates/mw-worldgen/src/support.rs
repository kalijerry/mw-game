//! 重力方块的兜底：沙和砂砾下面是空气时，把悬空的那一格换成砂岩或石头。
//!
//! 洞穴会把沙层下面掏空。重力方块（见 `mw_world::gravity`）一旦被检查到就会落下，
//! 不兜底的话，玩家在洞顶附近挖一下，一大片沙就会塌下来。
//! 本阶段按区块自下而上处理，同一根悬空的沙柱只需换最下面一格。
//! 对于 `y == oy`（`oy > 0`）的区块底面层，下方在另一个区块内，按 [`CaveStage`] 纯函数补查 `oy - 1`
//! 是否被洞穴或裂谷挖空，使跨区块结果与加载顺序无关。

use crate::access::{ChunkAccess, SIZE};
use crate::caves::CaveStage;
use crate::generator::{GenCtx, Stage};
use mw_world::AIR;

pub struct SupportStage;

impl Stage for SupportStage {
    fn name(&self) -> &'static str {
        "support"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let p = ctx.palette;
        if !chunk.may_contain(&[p.sand, p.red_sand, p.gravel]) {
            return;
        }
        let (ox, oy, oz) = chunk.origin();
        let cave = CaveStage::default();
        let support_of = |b| {
            if b == p.sand || b == p.red_sand {
                Some(p.decor.sandstone)
            } else if b == p.gravel {
                Some(p.stone)
            } else {
                None
            }
        };
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                if oy > 0 {
                    if let Some(support) = chunk.get(x, oy, z).and_then(support_of) {
                        let below_y = oy - 1;
                        let h = ctx.height.surface(ctx.seed, x, z);
                        if (2..=h - 4).contains(&below_y) && cave.is_cave(ctx.seed, x, below_y, z) {
                            chunk.set(x, oy, z, support);
                        }
                    }
                }
                for y in oy + 1..oy + SIZE {
                    let Some(support) = chunk.get(x, y, z).and_then(support_of) else {
                        continue;
                    };
                    if chunk.get(x, y - 1, z) == Some(AIR) {
                        chunk.set(x, y, z, support);
                    }
                }
            }
        }
    }
}
