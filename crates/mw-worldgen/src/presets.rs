//! 自定义世界预设：超平坦层厚配置、大群系、放大化与单一群系。
//!
//! 所有预设均保持纯函数、确定性与整数边界安全（无溢出、无浮点随机误差）。

use crate::access::{ChunkAccess, SIZE};
use crate::biome::Biome;
use crate::climate::{ClimateSource, LatticeClimate};
use crate::flat::FlatHeight;
use crate::generator::{GenCtx, Stage, WorldGen};
use crate::ores::ScatteredDeposits;
use crate::palette::Palette;
use crate::terrain::{HeightSource, LayeredTerrain, SEA_LEVEL};
use mw_world::BlockId;

/// 存档钉选的自定义层厚超平坦预设前缀。
pub const FLAT_PRESET_PREFIX: &str = "flat:";
/// 存档钉选的大群系预设名。
pub const LARGE_BIOMES_PRESET: &str = "large_biomes";
/// 存档钉选的放大化预设名。
pub const AMPLIFIED_PRESET: &str = "amplified";
/// 存档钉选的单一群系预设前缀。
pub const SINGLE_BIOME_PREFIX: &str = "single_biome:";

const MAX_FLAT_LAYERS: usize = 16;
const MAX_FLAT_HEIGHT: u16 = 256;

/// 始终返回同一生态的气候来源。
#[derive(Clone, Copy, Debug)]
pub struct SingleBiomeClimate(pub Biome);

impl ClimateSource for SingleBiomeClimate {
    fn tiers(&self, _seed: i64, _x: i64, _z: i64) -> (usize, usize) {
        (2, 2)
    }

    fn node_spacing(&self) -> i64 {
        384
    }

    fn biome(&self, _seed: i64, _x: i64, _z: i64) -> Biome {
        self.0
    }
}

/// 放大化地形高度来源：在默认地形之上放大海平面以上起伏并安全夹紧至 `4..=248`。
#[derive(Clone, Debug)]
pub struct AmplifiedTerrain {
    inner: LayeredTerrain,
}

impl Default for AmplifiedTerrain {
    fn default() -> Self {
        let mut inner = LayeredTerrain::default();
        inner.mountain.amp = inner.mountain.amp.saturating_mul(2);
        inner.ridge.amp = inner.ridge.amp.saturating_mul(2);
        for layer in &mut inner.hills {
            layer.amp = layer.amp.saturating_mul(3) / 2;
        }
        Self { inner }
    }
}

impl HeightSource for AmplifiedTerrain {
    fn surface(&self, seed: i64, x: i64, z: i64) -> i64 {
        let h = self.inner.surface(seed, x, z);
        if h <= SEA_LEVEL {
            h.clamp(4, 248)
        } else {
            let extra = h.saturating_sub(SEA_LEVEL);
            SEA_LEVEL
                .saturating_add(extra.saturating_mul(9) / 5)
                .clamp(4, 248)
        }
    }
}

/// 单个超平坦层（调色板方块编号与厚度）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlatLayerSpec {
    /// 层使用的调色板方块编号。
    pub block: BlockId,
    /// 层厚度（`>= 1`）。
    pub thickness: u16,
}

/// 解析 `"flat:<block>*<n>,..."` 为 `(方块短名, 厚度)` 列表；非自定义超平坦返回 `None`。
pub fn parse_flat_preset(preset: &str) -> Option<Result<Vec<(String, u16)>, String>> {
    let body = preset.strip_prefix(FLAT_PRESET_PREFIX)?;
    Some(parse_flat_layers(body))
}

/// 解析 `"block*thickness,..."` 列表并核对总层数与总高度上限。
pub fn parse_flat_layers(body: &str) -> Result<Vec<(String, u16)>, String> {
    if body.trim().is_empty() {
        return Err("超平坦层配置不能为空".to_owned());
    }
    let mut out = Vec::new();
    let mut total: u16 = 0;
    for part in body.split(',') {
        let (raw_name, raw_thick) = part
            .split_once('*')
            .ok_or_else(|| format!("超平坦层格式无效: {part}"))?;
        let name = raw_name.trim().to_ascii_lowercase();
        let name = name.strip_prefix("base:").unwrap_or(&name).to_owned();
        if name.is_empty() {
            return Err("超平坦层方块名为空".to_owned());
        }
        let thickness = raw_thick
            .trim()
            .parse::<u16>()
            .map_err(|_| format!("超平坦层厚度无效: {raw_thick}"))?;
        if thickness == 0 || thickness > MAX_FLAT_HEIGHT {
            return Err(format!("超平坦层厚度越界: {thickness}"));
        }
        total = total
            .checked_add(thickness)
            .filter(|&h| h <= MAX_FLAT_HEIGHT)
            .ok_or_else(|| format!("超平坦总高度超过 {MAX_FLAT_HEIGHT}"))?;
        out.push((name, thickness));
        if out.len() > MAX_FLAT_LAYERS {
            return Err(format!("超平坦层数超过 {MAX_FLAT_LAYERS}"));
        }
    }
    Ok(out)
}

/// 将方块短名映射到基础调色板方块编号。
pub fn palette_block(p: &Palette, name: &str) -> Result<BlockId, String> {
    let bare = name.strip_prefix("base:").unwrap_or(name);
    match bare {
        "air" => Ok(p.air),
        "bedrock" => Ok(p.bedrock),
        "stone" => Ok(p.stone),
        "dirt" => Ok(p.dirt),
        "grass" => Ok(p.grass),
        "sand" => Ok(p.sand),
        "red_sand" => Ok(p.red_sand),
        "gravel" => Ok(p.gravel),
        "water" => Ok(p.water),
        "snow" => Ok(p.snow),
        "deep_stone" => Ok(p.decor.deep_stone),
        "limestone" => Ok(p.decor.limestone),
        "sandstone" => Ok(p.decor.sandstone),
        "moss_stone" => Ok(p.decor.moss_stone),
        other => Err(format!("超平坦暂不支持方块: {other}")),
    }
}

/// 计算超平坦层列表的顶面最高实心方块 `y`（总高减 1）。
#[must_use]
pub fn flat_surface_y(layers: &[(String, u16)]) -> i64 {
    let total: i64 = layers.iter().map(|(_, n)| i64::from(*n)).sum();
    total.saturating_sub(1).max(0)
}

/// 按自定义层厚生成超平坦地形的阶段。
pub struct FlatLayersStage {
    layers: Vec<FlatLayerSpec>,
}

impl FlatLayersStage {
    fn block_at(&self, y: i64) -> Option<BlockId> {
        if y < 0 {
            return None;
        }
        let mut cursor: i64 = 0;
        for layer in &self.layers {
            let next = cursor.saturating_add(i64::from(layer.thickness));
            if y < next {
                return Some(layer.block);
            }
            cursor = next;
        }
        None
    }
}

impl Stage for FlatLayersStage {
    fn name(&self) -> &'static str {
        "flat_layers"
    }

    fn apply(&self, _ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        for y in oy..oy + SIZE {
            let Some(block) = self.block_at(y) else {
                continue;
            };
            if block == mw_world::AIR {
                continue;
            }
            for z in oz..oz + SIZE {
                for x in ox..ox + SIZE {
                    chunk.set(x, y, z, block);
                }
            }
        }
    }
}

/// 判断给定预设名是否为本模块负责的新增世界预设。
pub fn parse_single_biome(preset: &str) -> Option<Result<Biome, String>> {
    let slug = preset.strip_prefix(SINGLE_BIOME_PREFIX)?;
    Some(Biome::from_slug(slug).ok_or_else(|| format!("未知生态预设: {slug}")))
}

impl WorldGen {
    /// 按自定义层配置构建超平坦世界生成器。
    pub fn flat_custom(
        seed: i64,
        palette: Palette,
        raw_layers: &[(String, u16)],
    ) -> Result<Self, String> {
        let mut layers = Vec::with_capacity(raw_layers.len());
        for (name, thick) in raw_layers {
            layers.push(FlatLayerSpec {
                block: palette_block(&palette, name)?,
                thickness: *thick,
            });
        }
        let surface = flat_surface_y(raw_layers);
        let deposits = ScatteredDeposits::native_default(&palette);
        Ok(WorldGen {
            seed,
            palette,
            height: Box::new(FlatHeight(surface)),
            climate: Box::new(LatticeClimate::default()),
            deposits: Box::new(deposits),
            stages: vec![Box::new(FlatLayersStage { layers })],
            columns: Default::default(),
        })
    }

    /// 大群系预设：生态与起伏尺度放大 4 倍。
    pub fn large_biomes(seed: i64, palette: Palette) -> Self {
        let mut g = Self::standard(seed, palette);
        let climate = LatticeClimate::large_biomes();
        let terrain = LayeredTerrain {
            climate: climate.clone(),
            ..Default::default()
        };
        g.climate = Box::new(climate);
        g.height = Box::new(terrain);
        g
    }

    /// 放大化预设：显著抬升海平面以上地形落差并安全夹紧高度上限。
    pub fn amplified(seed: i64, palette: Palette) -> Self {
        let mut g = Self::standard(seed, palette);
        g.height = Box::new(AmplifiedTerrain::default());
        g
    }

    /// 单一群系预设：全图固定生成指定生态。
    pub fn single_biome(seed: i64, palette: Palette, biome: Biome) -> Self {
        let mut g = Self::standard(seed, palette);
        g.climate = Box::new(SingleBiomeClimate(biome));
        g
    }
}
