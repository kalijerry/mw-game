//! 不生成区块就取远处地表：供远景类画面使用，和世界生成用同一套规则。

use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, Registry};
use mw_worldgen::envelope::{column_bed, column_envelope, ColumnEnvelope};
use mw_worldgen::portals::NoPortals;
use mw_worldgen::province::LayeredProvinces;
use mw_worldgen::surface_ctx::{NoExclusion, SurfaceCtx};
use mw_worldgen::terrain::SEA_LEVEL;
use mw_worldgen::trees::{tree_at, Canopy, Shape, Tree};
use mw_worldgen::water_tone::water_tone;
use mw_worldgen::{Palette, WorldGen, FLAT_SURFACE};

mod aerial;
mod continent;
mod source;
pub use continent::LandSample;
pub use source::{FarKey, FarSource, FarSources};

/// 一个世界的远处地表取样器。可以挪到后台线程里用。
pub struct FarTerrain {
    pub(crate) gen: WorldGen,
    names: Registry,
    /// 超平坦：到处是同一高度的草地，没有树。
    flat: bool,
    definition: Option<continent::Profile>,
}

impl FarTerrain {
    /// 仅供已存区块后台差分使用。按名称映射到存档注册表，不能直接比较内部编号。
    pub fn baseline(&self, pos: mw_world::ChunkPos, registry: &Registry) -> mw_world::Chunk {
        let mut chunk = if self.flat {
            WorldGen::flat(self.gen.seed, self.gen.palette.clone()).chunk(pos)
        } else {
            self.gen.chunk(pos)
        };
        chunk.remap_blocks(|id| registry.lookup(self.name(id)).unwrap_or(mw_world::AIR));
        chunk
    }

    /// 海面那一格的高度。
    pub const SEA: i64 = SEA_LEVEL;

    /// 按世界种子、是否超平坦与生成器版本构造取样器。
    pub fn new(seed: i64, flat: bool, version: u32) -> Option<Self> {
        let mut names = Registry::new();
        let palette = Palette::register(&mut names).ok()?;
        let gen = match version {
            1 => WorldGen::standard(seed, palette),
            2 => WorldGen::standard_v2(seed, palette),
            _ => return None,
        };
        Some(Self {
            gen,
            names,
            flat,
            definition: None,
        })
    }

    /// 这一列从上往下看到的第一个方块：`(y, 方块名)`。不含树木、建筑和玩家改动。
    pub fn column(&self, x: i64, z: i64) -> (i64, &str) {
        if self.flat {
            return (FLAT_SURFACE, "base:grass");
        }
        let (y, id) = self.column_envelope(x, z).base_top;
        (y, self.name(id))
    }

    /// 这一列的原始高度包络，供 v2 远景消费可选桥跨、下探提示与水色覆盖。
    pub fn column_envelope(&self, x: i64, z: i64) -> ColumnEnvelope {
        if self.flat {
            let grass = self
                .names
                .lookup("base:grass")
                .unwrap_or(self.gen.palette.stone);
            return ColumnEnvelope {
                base_top: (FLAT_SURFACE, grass),
                bridge_span: None,
                carve_hint: None,
                water_tone_override: None,
            };
        }
        column_envelope(&self.gen.ctx(), x, z)
    }

    pub(crate) fn bridge_columns(
        &self,
        min: [Coord; 2],
        max: [Coord; 2],
    ) -> Vec<(BlockPos, Coord, BlockId)> {
        let ctx = SurfaceCtx {
            gen: &self.gen.ctx(),
            provinces: &LayeredProvinces::default(),
            portals: &NoPortals,
            exclusions: &NoExclusion,
        };
        crate::sample_bridge_columns(&ctx, min, max, |x, z| self.column_envelope(x, z))
    }

    /// 这一列水面以下的样子：水底地面的 `(y, 方块名)` 和水色编号。
    pub fn under_water(&self, x: i64, z: i64) -> (i64, &str, u8) {
        let ctx = self.gen.ctx();
        let (y, id) = column_bed(&ctx, x, z);
        let tone = water_tone(ctx.climate.biome(ctx.seed, x, z));
        (y, self.name(id), tone)
    }

    /// 这一列的地面高度，水下是水底。
    pub fn bed(&self, x: i64, z: i64) -> i64 {
        let ctx = self.gen.ctx();
        ctx.height.surface(ctx.seed, x, z)
    }

    /// 预计算 `[min, max]` 范围内的自然小村整平地块索引，供远景采样 O(1) 查询。
    /// 超平坦和未启用聚落的旧山海快照返回空索引。
    pub fn hamlet_clearings(&self, min: [i64; 2], max: [i64; 2]) -> HamletClearings {
        if self.flat
            || self
                .gen
                .height
                .mountains()
                .is_some_and(|m| !m.permits_settlements())
        {
            return HamletClearings::empty();
        }
        let ctx = self.gen.ctx();
        let cmin = [
            min[0]
                .saturating_sub(mw_hamlet::RADIUS)
                .div_euclid(mw_hamlet::CELL),
            min[1]
                .saturating_sub(mw_hamlet::RADIUS)
                .div_euclid(mw_hamlet::CELL),
        ];
        let cmax = [
            max[0]
                .saturating_add(mw_hamlet::RADIUS)
                .div_euclid(mw_hamlet::CELL),
            max[1]
                .saturating_add(mw_hamlet::RADIUS)
                .div_euclid(mw_hamlet::CELL),
        ];
        let cols = (cmax[0] - cmin[0] + 1).max(0) as usize;
        let rows = (cmax[1] - cmin[1] + 1).max(0) as usize;
        let mut cells = vec![None; cols * rows];
        for cz in cmin[1]..=cmax[1] {
            for cx in cmin[0]..=cmax[0] {
                if let Some(site) = mw_hamlet::site_in_cell(ctx.seed, ctx.height, cx, cz) {
                    let idx = (cz - cmin[1]) as usize * cols + (cx - cmin[0]) as usize;
                    cells[idx] = Some(site);
                }
            }
        }
        HamletClearings {
            origin_cell: cmin,
            cols,
            rows,
            cells,
        }
    }

    /// 以 `(x, z)` 为西北角、边长 `size` 的一小块上的树冠：`(顶面 y, 树叶名)`。
    pub fn canopy(&self, x: i64, z: i64, size: i64) -> Option<(i64, &str)> {
        let (root, tree) = self.tree(x, z, size)?;
        Some((root.base_y + tree.rise, self.name(tree.leaves)))
    }

    /// 同一小块上那棵树的廓形和树叶名。
    pub fn far_tree(&self, x: i64, z: i64, size: i64) -> Option<(Canopy, &str)> {
        let (_, tree) = self.tree(x, z, size)?;
        Some((tree, self.name(tree.leaves)))
    }

    /// 低分辨率格里的代表树，给出相对西北角的精确根列偏移。
    pub fn rooted_tree(
        &self,
        x: Coord,
        z: Coord,
        size: Coord,
    ) -> Option<([Coord; 2], Canopy, &str)> {
        let (root, tree) = self.tree(x, z, size)?;
        Some(([root.x - x, root.z - z], tree, self.name(tree.leaves)))
    }

    // 简化山海只执行地形阶段；旧快照可能仍携带植被参数。
    pub(crate) fn supports_relief(&self) -> bool {
        !self.flat
            && self
                .gen
                .height
                .mountains()
                .is_none_or(|m| m.surface_mode != mw_worldgen::landscape::SurfaceMode::Basic)
    }

    fn tree(&self, x: Coord, z: Coord, size: Coord) -> Option<(Tree, Canopy)> {
        if !self.supports_relief() || size <= 0 {
            return None;
        }
        let ctx = self.gen.ctx();
        if let Some(forest) = mw_worldgen::woodland::active(&ctx) {
            return forest.first(&ctx, x, z, size).map(|s| (s.tree, s.canopy));
        }
        // tree_at 内部先做坐标哈希早退；只找到第一棵就停，不再额外取格心地貌和坡度。
        let t = (z..z + size).find_map(|j| (x..x + size).find_map(|i| tree_at(&ctx, i, j)))?;
        let p = ctx.palette;
        let (_, leaves) = p.land.wood(t.species, (p.log, p.leaves));
        let crown = t.shape.crown();
        let low = crown.first()?.0;
        let high = crown.last()?.0;
        Some((
            t,
            Canopy {
                rise: t.trunk + high,
                thick: high - low + 1,
                pointed: matches!(t.shape, Shape::Cone | Shape::Giant),
                leaves,
            },
        ))
    }

    pub(crate) fn name(&self, id: BlockId) -> &str {
        self.names.def(id).map_or("base:stone", |d| d.name.as_str())
    }
}

/// 一片范围内自然小村整平地块的 O(1) 单元索引。
pub struct HamletClearings {
    origin_cell: [i64; 2],
    cols: usize,
    rows: usize,
    cells: Vec<Option<mw_hamlet::Site>>,
}

impl HamletClearings {
    /// 空索引，所有查询均不命中。
    pub fn empty() -> Self {
        Self {
            origin_cell: [0, 0],
            cols: 0,
            rows: 0,
            cells: Vec::new(),
        }
    }

    fn site_in(&self, cx: i64, cz: i64) -> Option<&mw_hamlet::Site> {
        let ix = cx.checked_sub(self.origin_cell[0])?;
        let iz = cz.checked_sub(self.origin_cell[1])?;
        if ix < 0 || iz < 0 || ix as usize >= self.cols || iz as usize >= self.rows {
            return None;
        }
        self.cells[iz as usize * self.cols + ix as usize].as_ref()
    }

    /// 坐标 `(x, z)` 落在小村整平地块内时返回地面高度。
    pub fn ground_at(&self, x: i64, z: i64) -> Option<i64> {
        let cx = x.div_euclid(mw_hamlet::CELL);
        let cz = z.div_euclid(mw_hamlet::CELL);
        let site = self.site_in(cx, cz)?;
        mw_hamlet::in_clearing(site, x, z).then_some(site.y)
    }

    /// 以 `(x0, z0)` 为西北角、边长 `size` 的方格是否与任意小村整平地块相交。
    pub fn touches(&self, x0: i64, z0: i64, size: i64) -> bool {
        if self.cells.is_empty() || size <= 0 {
            return false;
        }
        let x1 = x0 + size - 1;
        let z1 = z0 + size - 1;
        let cx0 = x0.div_euclid(mw_hamlet::CELL);
        let cx1 = x1.div_euclid(mw_hamlet::CELL);
        let cz0 = z0.div_euclid(mw_hamlet::CELL);
        let cz1 = z1.div_euclid(mw_hamlet::CELL);
        for cz in cz0..=cz1 {
            for cx in cx0..=cx1 {
                if let Some(site) = self.site_in(cx, cz) {
                    let r = mw_hamlet::RADIUS;
                    if site.x + r >= x0 && site.x - r <= x1 && site.z + r >= z0 && site.z - r <= z1
                    {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests;
