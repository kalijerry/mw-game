//! 山海大陆分级取样。视野内的真值交给同一份世界生成器，极远处只取山体轮廓。

use super::{FarTerrain, Palette, Registry, WorldGen};
use mw_world::Coord;
use mw_worldgen::landscape::{Definition, Recipe, SurfaceMode};

pub(super) struct Profile {
    digest: u64,
    recipes: Box<[Recipe]>,
}

/// 一个地貌样本的基底、水面或冰面及实际取样精度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandSample<'a> {
    /// 查询使用的世界格。
    pub at: [Coord; 2],
    /// 最高实心地面。
    pub bed: Coord,
    /// 水体或冰层的顶部，干地等于基底高度。
    pub level: Coord,
    /// 表面方块注册名。概览层使用所在大陆的雪线、表土与岩层。
    pub cover: &'a str,
    /// 开放水面，冰面不计入。
    pub water: bool,
    /// 是否为请求格的精确值，粗采样即使碰巧等高也为假。
    pub exact: bool,
}

impl FarTerrain {
    /// 用当前世界快照重建山海大陆。版本不符或方块不可用时不生成替代地形。
    pub fn mountains(seed: i64, version: u32, definition: &Definition) -> Result<Self, String> {
        if version != 1 {
            return Err(format!("不支持的山海大陆生成器版本 {version}"));
        }
        let mut names = Registry::new();
        let palette = Palette::register(&mut names).map_err(|_| "远景方块表注册失败")?;
        let gen = WorldGen::mountains(seed, palette.with_loose_layers(&mut names)?, definition)?;
        Ok(Self {
            gen,
            names,
            flat: false,
            definition: Some(Profile {
                digest: definition.digest(),
                recipes: definition.recipes.clone().into_boxed_slice(),
            }),
        })
    }

    /// 仅山海大陆携带完整定义摘要。
    pub fn definition_digest(&self) -> Option<u64> {
        self.definition.as_ref().map(|p| p.digest)
    }

    /// 当前世界海面格，内陆水位由各列给出。
    pub fn sea(&self) -> Coord {
        self.gen.height.mountains().map_or(Self::SEA, |m| m.sea)
    }

    /// 当前大陆规划缓存的占用槽位。
    pub fn cached_regions(&self) -> usize {
        self.gen
            .height
            .mountains()
            .map_or(0, |m| m.atlas().cached_regions())
    }

    /// 按格片中心采样山海大陆。步长 1 精确查询交接带，较大步长自动加密陡坡和水岸。
    /// 128 格以上仅取构造地貌，避免高空横跨多个大陆时触发全域水系计算。
    pub fn land_sample(&self, x: Coord, z: Coord, step: Coord) -> Option<LandSample<'_>> {
        let m = self.gen.height.mountains()?;
        let step = step.max(1);
        let center = |v: Coord| v.saturating_add(step / 2 - v.rem_euclid(step));
        let at = [center(x), center(z)];
        if step >= 128 {
            let (bed, index) = m.atlas().overview_with_recipe(at[0], at[1]);
            let r = &self.definition.as_ref()?.recipes[index];
            let water = bed < m.sea;
            let cover = if water {
                "base:water"
            } else if m.surface_mode == SurfaceMode::Basic {
                if bed > m.sea + r.relief * 3 / 4 {
                    "base:stone"
                } else {
                    "base:dirt"
                }
            } else if bed >= m.sea + r.snow_line {
                "base:snow"
            } else if bed <= m.sea + 1 {
                "base:sand"
            } else if bed > m.sea + r.relief * 3 / 4 {
                r.rock.as_str()
            } else {
                r.surface.as_str()
            };
            return Some(LandSample {
                at,
                bed,
                level: bed.max(m.sea),
                cover,
                water,
                exact: false,
            });
        }
        let mut c = m.sample(at[0], at[1]);
        let mut point = at;
        let mut exact = step == 1;
        if step > 1 && at != [x, z] {
            let edge = |a, b| {
                let other = m.sample(a, b);
                (c.level > c.bed) != (other.level > other.bed)
                    || c.cover != other.cover
                    || c.level.abs_diff(other.level) > 3
            };
            if edge(x, at[1]) || edge(at[0], z) || edge(x, z) {
                point = [x, z];
                c = m.sample(x, z);
                exact = true;
            }
        }
        Some(LandSample {
            at: point,
            bed: c.bed,
            level: c.level,
            cover: self.name(c.cover),
            water: c.cover == self.gen.palette.water,
            exact,
        })
    }
}
