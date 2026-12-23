//! 不生成区块就取远处地表：供远景类画面使用，和世界生成用同一套规则。
use crate::VoxelGame;
use mw_world::{BlockId, BlockRegistry, Registry};
use mw_worldgen::envelope::{column_bed, column_envelope, ColumnEnvelope};
use mw_worldgen::terrain::SEA_LEVEL;
use mw_worldgen::trees::canopy_in;
use mw_worldgen::versioning::DEFAULT_PRESET;
use mw_worldgen::water_tone::water_tone;
use mw_worldgen::{Palette, WorldGen, FLAT_PRESET, FLAT_SURFACE};

/// 高于这里不长树。
const TREE_LINE: i64 = 150;

/// 一个世界的远处地表取样器。可以挪到后台线程里用。
pub struct FarTerrain {
    gen: WorldGen,
    names: Registry,
    /// 超平坦：到处是同一高度的草地，没有树。
    flat: bool,
}

impl FarTerrain {
    /// 海面那一格的高度。
    pub const SEA: i64 = SEA_LEVEL;

    fn new(seed: i64, flat: bool, version: u32) -> Option<Self> {
        let mut names = Registry::new();
        let palette = Palette::register(&mut names).ok()?;
        let gen = if version == 2 {
            WorldGen::standard_v2(seed, palette)
        } else {
            WorldGen::standard(seed, palette)
        };
        Some(Self { gen, names, flat })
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
    /// 超平坦世界返回空索引。
    pub fn hamlet_clearings(&self, min: [i64; 2], max: [i64; 2]) -> HamletClearings {
        if self.flat {
            return HamletClearings::empty();
        }
        let ctx = self.gen.ctx();
        let cmin = [
            (min[0] - mw_hamlet::RADIUS).div_euclid(mw_hamlet::CELL),
            (min[1] - mw_hamlet::RADIUS).div_euclid(mw_hamlet::CELL),
        ];
        let cmax = [
            (max[0] + mw_hamlet::RADIUS).div_euclid(mw_hamlet::CELL),
            (max[1] + mw_hamlet::RADIUS).div_euclid(mw_hamlet::CELL),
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
    /// 是按掷点估的，用来画远处树林的廓形，不保证和走近后逐棵一致。
    pub fn canopy(&self, x: i64, z: i64, size: i64) -> Option<(i64, &str)> {
        if self.flat {
            return None;
        }
        let ctx = self.gen.ctx();
        let (cx, cz) = (x + size / 2, z + size / 2);
        let ground = ctx.height.surface(ctx.seed, cx, cz);
        if ground <= SEA_LEVEL + 1 || ground >= TREE_LINE {
            return None;
        }
        let biome = ctx.climate.biome(ctx.seed, cx, cz);
        let (rise, leaves) = canopy_in(&ctx, biome, x, z, size)?;
        // 陡坡上不长树，和生成时一样。
        let steep = [(x, z), (x + size, z + size)]
            .into_iter()
            .any(|(x, z)| (ctx.height.surface(ctx.seed, x, z) - ground).abs() > 3);
        if steep {
            return None;
        }
        Some((ground + rise, self.name(leaves)))
    }

    fn name(&self, id: BlockId) -> &str {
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

impl VoxelGame {
    /// 当前世界的远处地表。只有默认或超平坦预设的主世界给得出来，其余返回 `None`；
    /// 联机时还要服务端给了种子。
    pub fn far_terrain(&self) -> Option<FarTerrain> {
        if let Some(edits) = &self.remote_edits {
            let (seed, version, flat) = edits.far.filter(|_| self.active_dimension().is_main())?;
            return FarTerrain::new(seed, flat, version);
        }
        let (version, preset) = self.generator();
        let flat = preset == FLAT_PRESET;
        let usual = (preset == DEFAULT_PRESET || flat) && matches!(version, 1 | 2);
        if !usual || !self.active_dimension().is_main() {
            return None;
        }
        FarTerrain::new(self.seed(), flat, version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_worldgen::terrain::{HeightSource, LayeredTerrain};

    #[test]
    fn columns_follow_the_generator() {
        let far = FarTerrain::new(42, false, 1).unwrap();
        let far_v2 = FarTerrain::new(42, false, 2).unwrap();
        for (x, z) in [(0, 0), (900, -1300), (-2000, 700)] {
            let (y, name) = far.column(x, z);
            let ground = LayeredTerrain::default().surface(42, x, z);
            assert_eq!(y, ground.max(SEA_LEVEL), "{name}");
            assert_eq!(far.column_envelope(x, z), far_v2.column_envelope(x, z));
        }
    }

    #[test]
    fn flat_worlds_stay_flat_far_away() {
        let far = FarTerrain::new(42, true, 1).unwrap();
        for (x, z) in [(0, 0), (900, -1300), (-2000, 700)] {
            assert_eq!(far.column(x, z), (FLAT_SURFACE, "base:grass"));
            assert_eq!(far.canopy(x, z, 4), None);
        }
    }

    #[test]
    fn some_land_cells_carry_a_canopy_above_the_ground() {
        let far = FarTerrain::new(42, false, 1).unwrap();
        let mut found = 0;
        for x in (-800..800).step_by(64) {
            for z in (-800..800).step_by(64) {
                if let Some((top, name)) = far.canopy(x, z, 4) {
                    assert!(top > far.column(x + 2, z + 2).0, "{name}");
                    assert!(name.contains("leaves"), "{name}");
                    found += 1;
                }
            }
        }
        assert!(found > 0);
    }

    #[test]
    fn hamlet_clearings_match_sites_and_suppress_overlap() {
        let far = FarTerrain::new(2026, false, 1).unwrap();
        let r = 3 * mw_hamlet::CELL;
        let sites = mw_hamlet::sites_in(2026, &LayeredTerrain::default(), [-r, -r], [r, r]);
        assert!(!sites.is_empty());
        let clearings = far.hamlet_clearings([-r, -r], [r, r]);
        let s = sites[0];
        assert_eq!(clearings.ground_at(s.x, s.z), Some(s.y));
        assert_eq!(clearings.ground_at(s.x + mw_hamlet::RADIUS + 1, s.z), None);
        assert!(clearings.touches(s.x + mw_hamlet::RADIUS - 1, s.z, 4));
        assert!(!clearings.touches(s.x + mw_hamlet::RADIUS + 2, s.z, 4));
        let flat = FarTerrain::new(2026, true, 1).unwrap();
        assert_eq!(
            flat.hamlet_clearings([-r, -r], [r, r]).ground_at(s.x, s.z),
            None
        );
    }
}
