//! 版本化地形包。挂载时展开跨文件引用，存档只需保存选中的定义。
mod catalog;
mod validate;

pub use catalog::Catalog;
use mw_world::Coord;
use serde::{Deserialize, Serialize};

/// 内置包的清单原文，供宿主和外置包一同提交。
pub const MANIFEST: &str = include_str!("../../data/ranges/pack.txt");
/// 内置山海大陆的稳定标识。
pub const BUILTIN_ID: &str = "ranges:presets/grand";
/// 单份资源或完整快照的字节上限。
pub const MAX_FILE_BYTES: usize = 64 * 1024;

/// 内置包的分类相对路径和未解析内容。
pub fn builtin_files() -> impl Iterator<Item = (&'static str, &'static str)> {
    let mut parts = include_str!(concat!(env!("OUT_DIR"), "/ranges.txt")).split_terminator('\0');
    std::iter::from_fn(move || Some((parts.next()?, parts.next()?)))
}

/// 无外置包时的山海大陆定义。
#[must_use]
pub fn builtin() -> Definition {
    let mut catalog = Catalog::default();
    catalog
        .load("ranges", &Default::default(), builtin_files())
        .expect("内置地形包通过校验");
    catalog
        .into_definitions()
        .into_iter()
        .find(|d| d.id == BUILTIN_ID)
        .expect("内置山海大陆")
}

/// 可用的地貌算法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// 高山脊。
    Alpine,
    /// 冰蚀峡湾。
    Fjord,
    /// 岩溶石林。
    Karst,
}

/// 全部引用已经展开的大陆配方。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// 大陆配方标识。
    pub id: String,
    /// 选择权重。
    pub weight: u32,
    /// 地貌算法。
    pub shape: Shape,
    /// 直径，单位为格。
    pub size: Coord,
    /// 起伏高度，单位为格。
    pub relief: Coord,
    /// 侵蚀强度百分比。
    pub erosion: u32,
    /// 山脊间距，单位为格。
    pub spacing: Coord,
    /// 生态规则标识。
    pub biome: String,
    /// 降水强度百分比。
    pub rain: u32,
    /// 海面以上的雪线高度，单位为格。
    pub snow_line: Coord,
    /// 植被密度百分比。
    pub vegetation: u32,
    /// 调色板标识。
    pub palette: String,
    /// 表土方块注册名。
    pub surface: String,
    /// 岩层方块注册名。
    pub rock: String,
}

/// 仅影响山海大陆的实体表层。缺省沿用原有的整块地表。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceMode {
    /// 经典方块。
    #[default]
    Classic,
    /// 八分之一格量化的薄表层。
    Smooth,
    /// 只保留基础岩土和水体。
    Basic,
}

fn classic(mode: &SurfaceMode) -> bool {
    *mode == SurfaceMode::Classic
}

fn disabled(enabled: &bool) -> bool {
    !*enabled
}

/// 某一预设全部参数的独立快照。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    /// 快照结构版本。
    pub version: u32,
    /// 包 ID 与分类相对路径组成的稳定标识。
    pub id: String,
    /// 显示名。
    pub name: String,
    /// 建档时展示的简短介绍。
    pub description: String,
    /// 地表形态随存档固定。
    #[serde(default, skip_serializing_if = "classic")]
    pub surface_mode: SurfaceMode,
    /// 旧快照不补建村庄。
    #[serde(default, skip_serializing_if = "disabled")]
    pub settlements: bool,
    /// 海面世界坐标。
    pub sea: Coord,
    /// 海岸与内陆共用的水平扭曲强度。零保持原坐标与旧快照的规范字节。
    #[serde(default, skip_serializing_if = "unwarped")]
    pub coast_warp: u32,
    /// 水系算法版本。省略时原样恢复旧世界的河床和湖岸。
    #[serde(default, skip_serializing_if = "legacy_version")]
    pub hydrology_version: u8,
    /// 林木与高山生态的独立版本。零保留已有世界。
    #[serde(default, skip_serializing_if = "legacy_version")]
    pub ecology_version: u8,
    /// 按定义顺序选择的大陆配方。
    pub recipes: Vec<Recipe>,
}

fn legacy_version(value: &u8) -> bool {
    *value == 0
}

fn unwarped(value: &u32) -> bool {
    *value == 0
}

impl Definition {
    /// 固定字段顺序的紧凑 JSON，包含版本与全部生成参数。
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("纯整数、字符串和数组可写入 JSON")
    }

    /// 不读取目录，按与原始资源相同的范围、注册名和数量约束检查快照。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_FILE_BYTES {
            return Err("地形快照大于 64 KiB".into());
        }
        let definition: Self = serde_json::from_slice(bytes).map_err(|err| err.to_string())?;
        definition.validate()?;
        Ok(definition)
    }

    /// 对规范化快照计算稳定的 64 位内容摘要。
    #[must_use]
    pub fn digest(&self) -> u64 {
        self.encode().iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
    }
}
