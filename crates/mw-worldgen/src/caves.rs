//! 洞穴阶段：两个三维噪声场同时接近零时形成细长隧道，另有深处的大空腔和很深的裂谷。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::lattice::Layer;

mod span;
pub(crate) use span::CaveSpan;

/// 裂谷只在门控噪声高于此值的地方出现，约占半数面积。
const RAVINE_GATE: i64 = 0;

/// 大空腔只在这个高度以下，噪声高于 `CAVERN_FROM` 处挖开。
const CAVERN_TOP: i64 = 40;
const CAVERN_FROM: i64 = 72;

#[derive(Clone, Debug)]
pub struct CaveStage {
    pub tunnel_a: Layer,
    pub tunnel_b: Layer,
    pub cavern: Layer,
    pub tunnel_width: i64,
    /// 裂谷：二维噪声零线附近的一条窄缝，只在 `ravine_gate` 高的区域出现。
    pub ravine: Layer,
    pub ravine_gate: Layer,
    pub ravine_floor: Layer,
}

impl Default for CaveStage {
    fn default() -> Self {
        CaveStage {
            tunnel_a: Layer::new(0x401, 24, 100),
            tunnel_b: Layer::new(0x402, 24, 100),
            cavern: Layer::new(0x403, 40, 100),
            tunnel_width: 12,
            ravine: Layer::new(0x404, 80, 100),
            ravine_gate: Layer::new(0x405, 200, 100),
            ravine_floor: Layer::new(0x406, 48, 100),
        }
    }
}

impl CaveStage {
    pub fn is_cave(&self, seed: i64, x: i64, y: i64, z: i64) -> bool {
        let w = self.tunnel_width;
        let tunnel = self.tunnel_a.sample3(seed, x, y, z).abs() < w
            && self.tunnel_b.sample3(seed, x, y, z).abs() < w;
        tunnel
            || (y < CAVERN_TOP && self.cavern.sample3(seed, x, y, z) > CAVERN_FROM)
            || self.is_ravine(seed, x, y, z)
    }

    /// 裂谷：谷底在 12 到 22 格之间起伏，往上越来越宽，最宽约 6 格。
    pub fn is_ravine(&self, seed: i64, x: i64, y: i64, z: i64) -> bool {
        self.ravine_at(seed, x, z).is_some_and(|r| r.contains(y))
    }

    /// 该列的裂谷，不在裂谷区域时没有。
    fn ravine_at(&self, seed: i64, x: i64, z: i64) -> Option<Ravine> {
        (self.ravine_gate.sample(seed, x, z) > RAVINE_GATE).then(|| Ravine {
            bottom: 12 + (self.ravine_floor.sample(seed, x, z) + 100) / 20,
            off: self.ravine.sample(seed, x, z).abs(),
        })
    }
}

/// 一列里的裂谷。
struct Ravine {
    /// 谷底高度。
    bottom: i64,
    /// 离谷中线多远，按噪声值计。
    off: i64,
}

impl Ravine {
    fn contains(&self, y: i64) -> bool {
        y >= self.bottom && self.off < 2 + (y - self.bottom).min(30) * 4 / 30
    }
}

impl Stage for CaveStage {
    fn name(&self) -> &'static str {
        "caves"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        if oy + SIZE <= 2
            || ctx
                .height
                .surface_bounds(ctx.seed, ox, oz)
                .is_some_and(|(_, high)| oy > high - 4)
        {
            return;
        }
        // 噪声格点整个区块只算一次，第一次用到时才算；判定与 [`CaveStage::is_cave`] 相同。
        let mut fields = None;
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                // 洞顶至少留 4 格，地表与河床保持完整。
                let top = ctx.height.surface(ctx.seed, x, z) - 4;
                let ys = oy.max(2)..=top.min(oy + SIZE - 1);
                if ys.is_empty() {
                    continue;
                }
                let fields = fields.get_or_insert_with(|| {
                    CaveSpan::new(self, ctx.seed, [ox, oy, oz], oy + SIZE - 1)
                });
                let column = fields.as_ref().map(|s| s.column(self, ctx.seed, x, z));
                if column.as_ref().is_some_and(|c| c.is_empty()) {
                    continue;
                }
                for y in ys {
                    let open = column
                        .as_ref()
                        .map_or_else(|| self.is_cave(ctx.seed, x, y, z), |c| c.is_cave(y));
                    if open && chunk.get(x, y, z).is_some_and(|c| ctx.palette.is_rock(c)) {
                        chunk.set(x, y, z, ctx.palette.air);
                    }
                }
            }
        }
    }
}
