//! 区域资源表的数据结构、内置表加载与 JSON 解析入口。

use crate::{orbital::ClumpType, validate_tables};
use serde::Deserialize;
use std::fmt;

/// 区域表解析或校验失败时返回的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableError(
    /// 错误说明文本。
    pub String,
);

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for TableError {}

/// 成分条目的通用表示：`(名称, 权重)`。
pub type Part = (String, u32);

/// 没有写 `outcrop_count` 的矿床的露头列数（待平衡）。
pub const DEFAULT_OUTCROP_COLUMNS: u32 = 4;

/// 区域表中的一类矿床定义。
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    /// 矿床类型编号（同区内唯一）。
    pub id: String,
    /// 同区内抽取该矿床的权重。
    pub weight: u32,
    /// 中心生成高度闭区间 `(下界, 上界)`。
    pub y: (i64, i64),
    /// 矿体半径（格）。
    pub radius: i64,
    /// 主矿成分 `(矿名, 权重)`。
    pub main: Part,
    /// 伴生矿成分列表。
    pub companions: Vec<Part>,
    /// 可选的微量矿成分。
    pub trace: Option<Part>,
    /// 矿根编号。
    pub root: u8,
    /// 地表露头方块名（不含前缀）。缺省时由主矿推出：基础矿用各自的露头，其余用通用露头。
    #[serde(default)]
    pub outcrop: Option<String>,
    /// 每个矿床的露头列数（待平衡），缺省 4。
    #[serde(default)]
    pub outcrop_count: Option<u32>,
}

impl Kind {
    /// 按主矿、伴生矿、微量矿顺序迭代全部成分条目。
    pub fn parts(&self) -> impl Iterator<Item = &Part> {
        std::iter::once(&self.main)
            .chain(&self.companions)
            .chain(&self.trace)
    }
}

/// 三层深度带共用的通用容器。
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bands<T> {
    /// 浅层取值。
    pub shallow: T,
    /// 中层取值。
    pub mid: T,
    /// 深层取值。
    pub deep: T,
}

/// 区域零散矿点配置。
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scatter {
    /// 散点矿石名称。
    pub trace: String,
    /// 各深度带每区块柱的散点数量。
    pub counts: Bands<u32>,
}

/// 区域地下流体田权重配置。
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fluids {
    /// 各流体的 `(名称, 权重)` 列表。
    pub weights: Vec<Part>,
    /// 留给空田的权重。
    pub empty: u32,
}

/// 单个区域的完整资源分布表。
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionTable {
    /// 区域代号（`home`、`near`、`far`、`deep`、`reef`、`belt`）。
    pub region: String,
    /// 进入该区域所需的通行等级（无地面矿床区域为 `None`）。
    pub pass_level: Option<u8>,
    /// 浅、中、深三层深度带的高度闭区间。
    pub bands: Bands<(i64, i64)>,
    /// 该区域可生成的矿床类型列表。
    pub kinds: Vec<Kind>,
    /// 该区域独有的特产矿名列表。
    pub specialty: Vec<String>,
    /// 可选的零散矿点配置。
    pub scatter: Option<Scatter>,
    /// 地下流体田权重配置。
    pub fluids: Fluids,
    /// 岛体由另一阶段生成，只在此保留其矿根编号。
    #[serde(default)]
    pub reserved_roots: Vec<u8>,
    /// 碎石带矿团类型列表（其他区域为空）。
    #[serde(default)]
    pub clumps: Vec<ClumpType>,
    /// 可选三维矿脉形态/宿主/品位表扩展（缺失时回退既有行为）。
    #[serde(default)]
    pub vein_table: Option<crate::vein_table::VeinTableConfig>,
}

impl RegionTable {
    pub(crate) fn name(&self) -> &str {
        match self.region.as_str() {
            "home" => "本土",
            "near" => "近外域",
            "far" => "远外域",
            "deep" => "深外域",
            "reef" => "浮礁带",
            "belt" => "碎石带",
            other => other,
        }
    }

    pub(crate) fn salt(&self) -> u32 {
        let i = match self.region.as_str() {
            "home" => 0,
            "near" => 1,
            "far" => 2,
            "deep" => 3,
            "reef" => 4,
            "belt" => 5,
            _ => 6,
        };
        0x4f52_0000 + i * 256
    }

    pub(crate) fn check(&self) -> Result<(), TableError> {
        check(std::slice::from_ref(self))
    }
}

fn check(tables: &[RegionTable]) -> Result<(), TableError> {
    let errors = validate_tables(tables);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(TableError(errors.join("；")))
    }
}

/// 文件里的材料名与方块名都不含命名空间前缀。
pub fn parse_table(json: &str) -> Result<RegionTable, TableError> {
    let table: RegionTable = serde_json::from_str(json).map_err(|e| TableError(e.to_string()))?;
    table.check()?;
    Ok(table)
}

pub(crate) const BELT: &str = include_str!("../data/regions/belt.json");

/// 解析并联合校验全部六个内置区域表（`home`、`near`、`far`、`deep`、`reef`、`belt`）。
pub fn builtin_tables() -> Result<Vec<RegionTable>, TableError> {
    let all = [
        include_str!("../data/regions/home.json"),
        include_str!("../data/regions/near.json"),
        include_str!("../data/regions/far.json"),
        include_str!("../data/regions/deep.json"),
        include_str!("../data/regions/reef.json"),
        BELT,
    ]
    .into_iter()
    .map(parse_table)
    .collect::<Result<Vec<_>, _>>()?;
    check(&all)?;
    Ok(all)
}
