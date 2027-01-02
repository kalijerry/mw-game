//! 逐列近中景。只读生成器的坐标函数，不取区块、不写回世界。
use crate::{FarTerrain, HamletClearings};
use mw_world::Coord;
use mw_worldgen::{caves::CaveStage, tree_shapes, trees, woodland};

impl FarTerrain {
    /// 在半开窗口内逐列给出树干、树叶的区间，顶面高度不含在内。
    /// 只裁输出，不裁根点，跨窗口的树冠在每一侧都和生成区块一致。
    pub fn forest<'a>(
        &'a self,
        min: [Coord; 2],
        max: [Coord; 2],
        clearings: &HamletClearings,
        mut emit: impl FnMut([Coord; 2], Coord, Coord, Option<&'a str>),
    ) {
        if !self.supports_relief() || min[0] >= max[0] || min[1] >= max[1] {
            return;
        }
        let ctx = self.gen.ctx();
        // 没有碰到整平地的小片无需对每片叶子做聚落索引查询。
        let side = (max[0] - min[0]).max(max[1] - min[1]);
        let settled = clearings.touches(min[0], min[1], side);
        let mut put = |x, z, lo, hi, leaves| {
            if (min[0]..max[0]).contains(&x)
                && (min[1]..max[1]).contains(&z)
                && (!settled || clearings.ground_at(x, z).is_none())
            {
                emit([x, z], lo, hi, leaves);
            }
        };
        if let Some(forest) = woodland::active(&ctx) {
            // 每个八格网点至多一棵，按生成器同一网格调用 first，避免逐列重复查网点。
            let axis = |i: usize| {
                let start = (min[i] - woodland::MAX_REACH).div_euclid(8) * 8;
                (start..max[i] + woodland::MAX_REACH).step_by(8)
            };
            for z in axis(1) {
                for x in axis(0) {
                    let Some(stem) = forest.first(&ctx, x, z, 8) else {
                        continue;
                    };
                    let t = stem.tree;
                    if clearings.ground_at(t.x, t.z).is_some() {
                        continue;
                    }
                    let leaves = Some(self.name(stem.canopy.leaves));
                    for &[dx, dy, dz] in &stem.model.leaves {
                        let y = t.base_y + dy;
                        put(t.x + dx, t.z + dz, y, y + 1, leaves);
                    }
                    for &[dx, dy, dz] in &stem.model.wood {
                        let y = t.base_y + dy;
                        put(t.x + dx, t.z + dz, y, y + 1, None);
                    }
                }
            }
            return;
        }
        let p = ctx.palette;
        let axis = |i: usize| min[i] - tree_shapes::REACH..max[i] + tree_shapes::REACH;
        for z in axis(1) {
            for x in axis(0) {
                let Some(t) = trees::tree_at(&ctx, x, z) else {
                    continue;
                };
                if clearings.ground_at(x, z).is_some() {
                    continue;
                }
                let (_, leaf) = p.land.wood(t.species, (p.log, p.leaves));
                let leaves = Some(self.name(leaf));
                let top = t.base_y + t.trunk;
                let w = t.shape.width();
                let from = t.base_y + if w > 1 { -1 } else { 1 };
                for dz in 0..w {
                    for dx in 0..w {
                        put(x + dx, z + dz, from, top + 1, None);
                    }
                }
                // 与生成时相同的圆冠切角。树干所在列只保留干顶上方的叶片。
                let edge = |d: Coord| (-d).max(d - w + 1).max(0);
                for &(dy, r) in t.shape.crown() {
                    let y = top + dy;
                    for dz in -r..r + w {
                        for dx in -r..r + w {
                            let dist = edge(dx).pow(2) + edge(dz).pow(2);
                            if (dy > 0 || dist > 0) && (r < 2 || dist <= r * r + r / 2) {
                                put(x + dx, z + dz, y, y + 1, leaves);
                            }
                        }
                    }
                }
            }
        }
    }

    /// 岩壁上最大的可见洞口，给出洞顶埋深、高度。关闭时不取邻高、不查洞穴噪声。
    pub fn cliff_opening(
        &self,
        enabled: bool,
        [x, z]: [Coord; 2],
        surface: Coord,
        lowest_neighbor: impl FnOnce() -> Coord,
    ) -> [u8; 2] {
        if !enabled || !self.supports_relief() || surface < 7 {
            return [0; 2];
        }
        let exposed = surface - lowest_neighbor();
        if exposed < 6 {
            return [0; 2];
        }
        let cave = CaveStage::default();
        let mut best = [0; 2];
        let mut span = 0;
        // 生成器至少留四格岩顶，y=2 以下不挖。多留两格纵深，让洞唇后方见阴影。
        for depth in 4..=(exposed + 2).min(surface - 2).min(31) {
            if cave.is_cave(self.gen.seed, x, surface - depth, z) {
                span += 1;
                if span >= 2 && span > best[1] {
                    best = [depth as u8 + 1 - span, span];
                }
            } else {
                span = 0;
            }
        }
        best
    }
}
