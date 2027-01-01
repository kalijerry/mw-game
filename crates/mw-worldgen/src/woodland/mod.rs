//! 山海林木：相邻区块、远景和林下植被共享格网树位与按需构造的树形。

mod floor;
mod model;
mod underground;

use crate::access::{ChunkAccess, SIZE};
use crate::climate::Biome;
use crate::hash::{below, hash2};
use crate::land::Species;
use crate::landscape::{Definition, SurfaceMode};
use crate::lattice::Layer;
use crate::trees::{Canopy, Shape, Tree};
use crate::GenCtx;
use mw_world::Coord;
use std::sync::OnceLock;

pub use floor::{hostile_allowed, Habitat, Weights};
pub use model::Model;
pub(crate) use underground::{caves, deposits};

/// 最大冠半径。最宽阔叶分枝到第五格，末梢叶簇再向外两格。
pub const MAX_REACH: Coord = 7;
/// 从土面到树梢的最大距离。
pub const MAX_HEIGHT: Coord = 22;
const SPACING: Coord = 8;
const VARIANTS: usize = 8;
const SPECIES: [Species; 3] = [Species::Oak, Species::Birch, Species::Pine];

/// 仅新版完整地貌启用。旧档没有该字段，仍使用原来的生成规则。
pub fn enabled(def: &Definition) -> bool {
    def.ecology_version == 1 && def.surface_mode != SurfaceMode::Basic
}

/// 查询当前世界的新版林木；没有时沿用原先的树形和地表规则。
pub fn active<'a>(ctx: &GenCtx<'a>) -> Option<&'a Forest> {
    let forest = &ctx.height.mountains()?.forest;
    forest.enabled.then_some(forest)
}

/// 一棵树的世界锚点、体素形状和远景外形。
pub struct Stem<'a> {
    /// 坐标与原木材质所属树种。
    pub tree: Tree,
    /// 由实际树形的最高和最低叶层计算。
    pub canopy: Canopy,
    /// 树形库中的同一棵树，供逐格查询使用。
    pub model: &'a Model,
    /// 同类树种在密林里会长出较高的树干。
    pub dense: bool,
}

/// 每棵树只引用一份不可变模板。每个树种分开建库，未访问的变体不占体素存储。
pub struct Forest {
    seed: i64,
    enabled: bool,
    models: [OnceLock<Box<[OnceLock<Model>]>>; SPECIES.len()],
}

impl Forest {
    pub(crate) fn new(seed: i64, def: &Definition) -> Self {
        Self {
            seed,
            enabled: enabled(def),
            models: Default::default(),
        }
    }

    /// 指定树种已经生成的模板数量，查询本身不触发初始化。
    pub fn ready(&self, species: Species) -> usize {
        SPECIES
            .iter()
            .position(|&s| s == species)
            .and_then(|i| self.models[i].get())
            .map_or(0, |bank| bank.iter().filter(|m| m.get().is_some()).count())
    }

    fn model(&self, index: usize, dense: bool, variant: usize) -> &Model {
        let bank =
            self.models[index].get_or_init(|| (0..2 * VARIANTS).map(|_| OnceLock::new()).collect());
        let n = variant + usize::from(dense) * VARIANTS;
        bank[n].get_or_init(|| {
            let seed = hash2(self.seed, 0x3504, index as Coord, n as Coord) as i64;
            model::grow(seed, SPECIES[index] == Species::Pine, dense)
        })
    }

    fn candidate(&self, ctx: &GenCtx, x: Coord, z: Coord, h: u64) -> Option<Stem<'_>> {
        // 出生点保留完整的起步空间。
        if x.unsigned_abs().max(z.unsigned_abs()) <= MAX_REACH as u64 + 3 {
            return None;
        }
        let c = ctx.height.land_column(x, z)?;
        if c.vegetation == 0 || c.level != c.bed || c.soil == 0 {
            return None;
        }
        let dense =
            Layer::new(0x3505, 80, 100).sample(self.seed, x, z) + Coord::from(c.rain) / 2 > 35;
        let density =
            u64::from(c.vegetation) * (40 + u64::from(c.rain)) / if dense { 64 } else { 350 };
        if below(h.rotate_left(27), 100) >= density.min(95) {
            return None;
        }
        for (dx, dz) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
            let other = ctx
                .height
                .land_column(x.checked_add(dx)?, z.checked_add(dz)?)?;
            if c.bed.abs_diff(other.bed) > 2 || other.level != other.bed {
                return None;
            }
        }
        let index = if c.biome == Biome::Taiga || (c.biome == Biome::Highland && h & 3 != 0) {
            2
        } else {
            usize::from(below(h.rotate_left(5), 3) == 0)
        };
        let model = self.model(
            index,
            dense,
            below(h.rotate_left(41), VARIANTS as u64) as usize,
        );
        let species = SPECIES[index];
        let pointed = species == Species::Pine;
        let shape = if pointed {
            Shape::Cone
        } else if dense {
            Shape::Tall
        } else {
            Shape::Round
        };
        let tree = Tree {
            x,
            z,
            base_y: c.bed,
            trunk: model.trunk,
            shape,
            species,
        };
        let p = ctx.palette;
        let (_, leaves) = p.land.wood(species, (p.log, p.leaves));
        let canopy = Canopy {
            rise: model.high,
            thick: model.high - model.low + 1,
            pointed,
            leaves,
        };
        Some(Stem {
            tree,
            canopy,
            model,
            dense,
        })
    }

    // 仅枚举覆盖窗口的格点。坐标先向下整除，负数零界两侧采用同一余量。
    fn visit<'a>(
        &'a self,
        ctx: &GenCtx,
        min: [Coord; 2],
        max: [Coord; 2],
        mut f: impl FnMut(Stem<'a>) -> bool,
    ) {
        for j in min[1].div_euclid(SPACING)..=max[1].div_euclid(SPACING) {
            for i in min[0].div_euclid(SPACING)..=max[0].div_euclid(SPACING) {
                let h = hash2(self.seed, 0x3506, i, j);
                // 每个八格网点先选一个四格子区。远景每轴只存一位偏移，
                // 用与桌面取样相同的两位选子区中的根列，树干中心就在 1.5 或 2.5。
                let pick = |cell: Coord, v| cell * SPACING + 4 * below(v, 2) as Coord;
                let x0 = pick(i, h);
                let z0 = pick(j, h.rotate_left(13));
                let mixed = (x0.wrapping_mul(0x1f35_1f35) ^ z0.wrapping_mul(0x5f35_6495)) >> 9;
                let x = x0 + 1 + (mixed & 1);
                let z = z0 + 1 + ((mixed >> 1) & 1);
                if x < min[0] || x > max[0] || z < min[1] || z > max[1] {
                    continue;
                }
                if let Some(stem) = self.candidate(ctx, x, z, h) {
                    if !f(stem) {
                        return;
                    }
                }
            }
        }
    }

    /// 半开正方形中的第一个根点。一格查询取得单棵树，四格远景片沿用同一组根点。
    pub fn first(&self, ctx: &GenCtx, x: Coord, z: Coord, size: Coord) -> Option<Stem<'_>> {
        if size <= 0 {
            return None;
        }
        let mut found = None;
        self.visit(
            ctx,
            [x, z],
            [x.saturating_add(size - 1), z.saturating_add(size - 1)],
            |s| {
                found = Some(s);
                false
            },
        );
        found
    }

    fn overlap(&self, ctx: &GenCtx, x: Coord, z: Coord, mut f: impl FnMut(Stem<'_>)) {
        let min = [x, z].map(|v| v.saturating_sub(MAX_REACH));
        let max = [x, z].map(|v| v.saturating_add(SIZE - 1 + MAX_REACH));
        self.visit(ctx, min, max, |s| {
            f(s);
            true
        });
    }

    pub(crate) fn plant(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (x, y, z) = chunk.origin();
        let Some(map) = ctx.height.mountains() else {
            return;
        };
        if y > map.tree_line() + MAX_HEIGHT || y.saturating_add(SIZE) <= map.sea + 3 {
            return;
        }
        let possible = [0, -SIZE, SIZE].iter().any(|dx| {
            [0, -SIZE, SIZE].iter().any(|dz| {
                ctx.height
                    .surface_bounds(ctx.seed, x.saturating_add(*dx), z.saturating_add(*dz))
                    .is_none_or(|(lo, hi)| y.saturating_add(SIZE) > lo + 1 && y <= hi + MAX_HEIGHT)
            })
        });
        if !possible {
            return;
        }
        let p = ctx.palette;
        self.overlap(ctx, x, z, |s| {
            let t = s.tree;
            if t.base_y + s.canopy.rise < y || t.base_y + 1 >= y.saturating_add(SIZE) {
                return;
            }
            let (log, leaves) = p.land.wood(t.species, (p.log, p.leaves));
            for (points, block) in [(&s.model.wood, log), (&s.model.leaves, leaves)] {
                for &[dx, dy, dz] in points {
                    let (Some(ax), Some(az)) = (t.x.checked_add(dx), t.z.checked_add(dz)) else {
                        continue;
                    };
                    let ay = t.base_y + dy;
                    let Some(old) = chunk.get(ax, ay, az) else {
                        continue;
                    };
                    if old == p.air || (block == log && p.is_tree(old)) {
                        chunk.set(ax, ay, az, block);
                    }
                }
            }
        });
    }
}
