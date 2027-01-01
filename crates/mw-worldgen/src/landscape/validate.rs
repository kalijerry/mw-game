//! 对源文件与存档快照共用的校验。
use super::{Coord, Definition};
use std::collections::BTreeSet;

pub(super) fn version(value: u32) -> Result<(), String> {
    if value != 1 {
        return Err(format!("version 不支持 {value}，需要 1"));
    }
    Ok(())
}

pub(super) fn resource(id: &str, class: &str) -> bool {
    let Some((namespace, path)) = id.split_once(':') else {
        return false;
    };
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-');
    let mut parts = path.split('/');
    id.len() <= 128
        && (1..=64).contains(&namespace.len())
        && namespace.bytes().all(plain)
        && parts.next() == Some(class)
        && path.contains('/')
        && parts.all(|part| {
            !matches!(part, "" | "." | "..") && part.bytes().all(|b| plain(b) || b == b'.')
        })
}

fn range<T: PartialOrd + std::fmt::Display>(
    field: &str,
    value: T,
    low: T,
    high: T,
) -> Result<(), String> {
    if value < low || value > high {
        return Err(format!("{field} 为 {value}，需在 {low}..={high} 范围内"));
    }
    Ok(())
}

pub(super) fn preset(
    name: &str,
    description: &str,
    sea: Coord,
    count: usize,
) -> Result<(), String> {
    if name.trim().is_empty() || name.chars().any(char::is_control) || name.chars().count() > 32 {
        return Err("name 需要 1 到 32 个可显示字符".into());
    }
    if description.chars().any(char::is_control) || description.chars().count() > 128 {
        return Err("description 最长 128 个可显示字符".into());
    }
    range("sea", sea, 32, 128)?;
    // 固定 97² 节点，每节点预留 32 字节。按每种大陆各保留一个网格估算。
    let bytes = count.saturating_mul(97 * 97 * 32);
    if count == 0 || bytes > 16 * 97 * 97 * 32 {
        return Err(format!(
            "continents 需 1 到 16 项，当前网格估算 {bytes} 字节"
        ));
    }
    Ok(())
}

pub(super) fn weight(value: u32) -> Result<(), String> {
    range("weight", value, 1, 1_000_000)
}

pub(super) fn continent(
    size: Coord,
    relief: Coord,
    erosion: u32,
    spacing: Coord,
) -> Result<(), String> {
    range("size", size, 1024, 32768)?;
    range("relief", relief, 64, 2048)?;
    range("erosion", erosion, 0, 100)?;
    range("spacing", spacing, 64, 4096)
}

pub(super) fn biome(rain: u32, snow_line: Coord, vegetation: u32) -> Result<(), String> {
    range("rain", rain, 0, 100)?;
    range("snow_line", snow_line, 0, 2048)?;
    range("vegetation", vegetation, 0, 100)
}

pub(super) fn palette(surface: &str, rock: &str) -> Result<(), String> {
    if !matches!(
        surface,
        "base:grass" | "base:dirt" | "base:sand" | "base:red_sand" | "base:gravel"
    ) {
        return Err(format!("surface 不支持方块 {surface}"));
    }
    if !matches!(
        rock,
        "base:stone" | "base:deep_stone" | "base:limestone" | "base:sandstone" | "base:moss_stone"
    ) {
        return Err(format!("rock 不支持方块 {rock}"));
    }
    Ok(())
}

impl Definition {
    /// 检查展开后的定义。宿主在修改参数后可再次调用。
    pub fn validate(&self) -> Result<(), String> {
        version(self.version)?;
        range("hydrology_version", self.hydrology_version, 0, 1)?;
        range("ecology_version", self.ecology_version, 0, 1)?;
        range("coast_warp", self.coast_warp, 0, 100)?;
        if !resource(&self.id, "presets") {
            return Err(format!("id 无效 {}", self.id));
        }
        preset(&self.name, &self.description, self.sea, self.recipes.len())?;
        let mut seen = BTreeSet::new();
        for r in &self.recipes {
            if !resource(&r.id, "continents") || !seen.insert(&r.id) {
                return Err(format!("continents.id 无效或重复 {}", r.id));
            }
            if !resource(&r.biome, "biomes") || !resource(&r.palette, "palettes") {
                return Err(format!("biome 或 palette 标识无效 {}", r.id));
            }
            weight(r.weight)?;
            continent(r.size, r.relief, r.erosion, r.spacing)?;
            biome(r.rain, r.snow_line, r.vegetation)?;
            palette(&r.surface, &r.rock)?;
        }
        Ok(())
    }
}
