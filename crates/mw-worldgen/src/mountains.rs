//! 山海大陆的实体地形。地表、积水、土层和生态由一次水平取样决定。

mod foundation;
mod surface;
use crate::access::{ChunkAccess, SIZE};
use crate::climate::{Biome, ClimateSource};
use crate::landscape::{Definition, Shape, SurfaceMode};
use crate::massif::{self, Atlas};
use crate::presets::palette_block;
use crate::strata::Strata;
use crate::terrain::HeightSource;
use crate::{GenCtx, Palette, WorldGen};
use mw_world::{BlockId, Coord};
use std::sync::Arc;
pub use surface::{register_loose_layers, LooseLayers};

struct Material {
    rain: u8,
    ground: BlockId,
    rock: BlockId,
    snow: Coord,
    vegetation: u8,
}

/// 同一世界的山系、气候及注册表映射。
pub struct Mountains {
    pub(crate) forest: crate::woodland::Forest,
    pub(crate) atlas: Atlas,
    materials: Vec<Material>,
    palette: Palette,
    /// 世界海平面，湖泊和支流拥有自己的水位。
    pub sea: Coord,
    /// 决定生成哪些地表与装饰阶段。
    pub surface_mode: SurfaceMode,
    /// 只有新定义显式要求聚落时，宿主才安装建筑阶段。
    pub settlements: bool,
}

/// 生成和绘制使用的同一列，坐标均指方块本身。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surface {
    /// 最高基底格与其材质。
    pub bed: Coord,
    pub top: BlockId,
    /// 含水或冰的顶层，干地等于基底。
    pub level: Coord,
    pub cover: BlockId,
    pub biome: Biome,
    /// 该格植被密度百分比，水面、裸岩及雪地为零。
    pub vegetation: u8,
    pub(crate) rain: u8,
    pub(crate) soil: u8,
    rock: BlockId,
}

impl WorldGen {
    /// 建立独立的地貌与材质表，复用原有的地下、矿床与生物阶段。
    pub fn mountains(seed: i64, palette: Palette, definition: &Definition) -> Result<Self, String> {
        definition.validate()?;
        let mut recipes = Vec::new();
        let mut materials = Vec::new();
        for r in &definition.recipes {
            recipes.push(massif::Recipe {
                shape: match r.shape {
                    Shape::Alpine => massif::Shape::Alpine,
                    Shape::Fjord => massif::Shape::Fjord,
                    Shape::Karst => massif::Shape::Karst,
                },
                weight: r.weight,
                size: r.size,
                relief: r.relief,
                erosion: r.erosion,
                rain: r.rain,
                snow_line: r.snow_line,
                spacing: r.spacing,
            });
            materials.push(Material {
                rain: r.rain as u8,
                ground: palette_block(&palette, &r.surface)?,
                rock: palette_block(&palette, &r.rock)?,
                snow: definition.sea + r.snow_line,
                vegetation: u8::try_from(r.vegetation).map_err(|_| "植被密度超限")?,
            });
        }
        let map = Arc::new(Mountains {
            forest: crate::woodland::Forest::new(seed, definition),
            atlas: Atlas::new(seed, definition.sea, recipes)?
                .with_coast_warp(definition.coast_warp)
                .with_hydrology(definition.hydrology_version)?,
            materials,
            palette: palette.clone(),
            sea: definition.sea,
            surface_mode: definition.surface_mode,
            settlements: definition.settlements,
        });
        let mut gen = Self::standard(seed, palette);
        match map.surface_mode {
            SurfaceMode::Classic => {}
            SurfaceMode::Basic => gen.stages.truncate(1),
            SurfaceMode::Smooth => {
                let layers = gen
                    .palette
                    .loose_layers
                    .clone()
                    .ok_or("平缓地表需要登记松散表层")?;
                gen.stages.push(Box::new(layers));
            }
        }
        gen.height = Box::new(map.clone());
        gen.climate = Box::new(map);
        Ok(gen)
    }
}

impl Mountains {
    /// 所有配方中最高的雪线，高于此处没有树干起点。
    pub(crate) fn tree_line(&self) -> Coord {
        self.materials
            .iter()
            .map(|m| m.snow)
            .max()
            .unwrap_or(self.sea)
    }

    /// 供高空概览查询，仅用于选择细化范围。
    pub fn atlas(&self) -> &Atlas {
        &self.atlas
    }

    /// 将山系的列信息转为当前世界的生态与材质，供远近景共同查询。
    pub fn sample(&self, x: Coord, z: Coord) -> Surface {
        let c = self.atlas.column(x, z);
        let m = &self.materials[c.recipe];
        let p = &self.palette;
        let level = c.water.unwrap_or(c.bed);
        let (biome, top, vegetation) = if c.water.is_some() {
            let bed = if c.river {
                p.gravel
            } else if c.lake {
                p.decor.clay
            } else {
                p.sand
            };
            (Biome::Riverbank, bed, 0)
        } else if c.snow {
            (Biome::SnowRidge, p.snow, 0)
        } else if c.rock {
            (Biome::Highland, m.rock, 0)
        } else if c.bed <= self.sea + 1 {
            (Biome::Riverbank, p.sand, 0)
        } else {
            let biome = if m.ground == p.red_sand {
                Biome::RedSand
            } else if m.ground == p.gravel {
                Biome::GravelFlat
            } else if m.ground == p.sand {
                Biome::Scrub
            } else if c.bed >= m.snow - 96 {
                Biome::Taiga
            } else if c.bed > self.sea + 48 {
                Biome::Highland
            } else {
                Biome::Meadow
            };
            (biome, m.ground, m.vegetation)
        };
        let cover = match c.water {
            Some(y) if y >= m.snow && y > self.sea => p.decor.ice,
            Some(_) => p.water,
            None => top,
        };
        let (top, cover, vegetation) = if self.surface_mode == SurfaceMode::Basic {
            let ground = if c.rock || c.soil == 0 {
                p.stone
            } else {
                p.dirt
            };
            (ground, if c.water.is_some() { p.water } else { ground }, 0)
        } else {
            (top, cover, vegetation)
        };
        Surface {
            rain: m.rain,
            bed: c.bed,
            top,
            level,
            cover,
            biome,
            vegetation,
            soil: c.soil,
            rock: m.rock,
        }
    }
}

impl HeightSource for Arc<Mountains> {
    fn mountains(&self) -> Option<&Mountains> {
        Some(self)
    }

    fn surface(&self, _: i64, x: Coord, z: Coord) -> Coord {
        self.atlas.column(x, z).bed
    }
}

impl ClimateSource for Arc<Mountains> {
    fn tiers(&self, seed: i64, x: Coord, z: Coord) -> (usize, usize) {
        crate::climate::tiers_of(self.biome(seed, x, z))[0]
    }

    fn node_spacing(&self) -> Coord {
        64
    }

    fn biome(&self, _: i64, x: Coord, z: Coord) -> Biome {
        self.sample(x, z).biome
    }
}

pub(crate) fn fill_chunk(ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let p = ctx.palette;
    let basic = ctx
        .height
        .mountains()
        .is_some_and(|m| m.surface_mode == SurfaceMode::Basic);
    if oy + SIZE <= 1 {
        chunk.fill_cells(p.bedrock);
        return;
    }
    if ctx
        .height
        .surface_bounds(ctx.seed, ox, oz)
        .is_some_and(|(_, high)| oy > high)
    {
        return;
    }
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let c = ctx.height.land_column(x, z).expect("已选择山海大陆");
            let base = c.bed - Coord::from(c.soil);
            let mut strata = None;
            for y in oy..=(oy + SIZE - 1).min(c.level) {
                let block = match y {
                    ..=0 => p.bedrock,
                    _ if y == c.level => c.cover,
                    _ if y > c.bed => p.water,
                    _ if y == c.bed => c.top,
                    _ if y > base => {
                        if [p.grass, p.snow].contains(&c.top) {
                            p.dirt
                        } else {
                            c.top
                        }
                    }
                    _ if basic => p.stone,
                    _ if y < 24 => p.decor.deep_stone,
                    _ if base - y >= Strata::MAX_DEPTH => c.rock,
                    _ => strata
                        .get_or_insert_with(|| Strata::column(ctx, c.biome, x, z))
                        .rock(base - y + 1, c.rock, p),
                };
                chunk.set(x, y, z, block);
            }
        }
    }
}
