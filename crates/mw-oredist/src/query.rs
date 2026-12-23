//! 区域矿床的纯查询：给定矩形，列出锚点落在其中的矿床及其信息。
//! 不读区块、不依赖勘测模块，结果只由区域表、种子与高度来源决定。

use crate::world_ore::DepositInfo;
use crate::{RegionDeposits, RegionTable, TableError};
use mw_worldgen::{
    ores::DepositSource, palette::BlockId, terrain::HeightSource, vein_grade::GradeTier,
    vein_types::VeinArchetype,
};

/// 区域矿床的单元边长、边距与出现率（百分比），区块阶段与本查询共用。
pub const DEPOSIT_CELL: i64 = 96;
/// 见 [`DEPOSIT_CELL`]。
pub const DEPOSIT_MARGIN: i64 = 16;
/// 见 [`DEPOSIT_CELL`]。
pub const DEPOSIT_PRESENT: u64 = 65;

fn band(t: &RegionTable, y: i64) -> &'static str {
    if y >= t.bands.shallow.0 {
        "shallow"
    } else if y >= t.bands.mid.0 {
        "mid"
    } else {
        "deep"
    }
}

/// 锚点落在闭矩形 `rect = [x0, z0, x1, z1]` 内的矿床，顺序与 `anchors_in` 相同（先 z 格后 x 格）。
/// `center` 与 `root` 都是矿体中心（矿根就在中心）；`main` 为主矿名，`comp` 为完整成分
/// （主矿、伴生、微量，名称不含命名空间）；`band` 按中心深度归入 `shallow`、`mid`、`deep`；
/// `remaining` 是未开采时的矿体格数（含矿根）。表无效时返回错误。
pub fn deposits_in_rect(
    table: &RegionTable,
    seed: i64,
    height: &dyn HeightSource,
    rect: [i64; 4],
) -> Result<Vec<DepositInfo>, TableError> {
    // 只要锚点与矿体几何，方块编号用不到，任意给定。
    let src = RegionDeposits::standard(table, &|_| Some(BlockId(0)))?;
    let kinds = src.kinds();
    Ok(src
        .anchors_in(seed, height, rect[0], rect[1], rect[2], rect[3])
        .into_iter()
        .map(|d| {
            let k = &table.kinds[d.kind];
            let at = [d.x, d.y, d.z];
            DepositInfo {
                center: at,
                main: k.main.0.clone(),
                comp: k.parts().cloned().collect(),
                band: band(table, d.y).to_owned(),
                remaining: d.body_cells(seed, kinds),
                root: at,
            }
        })
        .collect())
}

/// 面向 `mw-survey` / 上层查询的扩展矿脉元数据（兼容旧 [`DepositInfo`]，无 UI 或 I/O）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VeinDepositInfo {
    /// 基础矿床读数（中心、主矿、成分、深度带、剩余格数、矿根）。
    pub base: DepositInfo,
    /// 分配的三维矿脉几何原型。
    pub archetype: VeinArchetype,
    /// 主轴/走向方向向量（定点 `1000`）。
    pub axis: [i64; 3],
    /// 矿床深度区间 `(y_min, y_max)`。
    pub depth_range: (i64, i64),
    /// 四级品位目标比例估算（`[Alteration, LowGrade, Standard, Rich]`，合计 100）。
    pub grade_pct: [u8; 4],
}

/// 按归一化距离比值估算矿脉品位壳层。
pub const fn estimate_grade_tier(ratio_q10: i64, is_stringer: bool) -> GradeTier {
    mw_worldgen::vein_grade::grade_from_ratio_q10(ratio_q10, is_stringer)
}

/// 查询闭矩形 `rect = [x0, z0, x1, z1]` 内矿床的扩展三维矿脉元数据（纯只读）。
pub fn vein_deposits_in_rect(
    table: &RegionTable,
    seed: i64,
    height: &dyn HeightSource,
    rect: [i64; 4],
) -> Result<Vec<VeinDepositInfo>, TableError> {
    let base_list = deposits_in_rect(table, seed, height, rect)?;
    let archs = table
        .vein_table
        .as_ref()
        .map(crate::vein_table::VeinTableConfig::worldgen_archetypes)
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| VeinArchetype::CORE.to_vec());
    let grade_pct = table
        .vein_table
        .as_ref()
        .and_then(|vt| vt.grade_profile)
        .map(|gp| [gp.alteration_pct, gp.low_pct, gp.standard_pct, gp.rich_pct])
        .unwrap_or([22, 36, 32, 10]);
    Ok(base_list
        .into_iter()
        .enumerate()
        .map(|(idx, base)| {
            let archetype = archs[idx % archs.len()];
            let depth_range = match base.band.as_str() {
                "shallow" => table.bands.shallow,
                "mid" => table.bands.mid,
                _ => table.bands.deep,
            };
            let axis = match archetype {
                VeinArchetype::MagmaticPipe => [0, 1000, 0],
                VeinArchetype::FaultLode => [707, 707, 0],
                _ => [1000, 0, 0],
            };
            VeinDepositInfo {
                base,
                archetype,
                axis,
                depth_range,
                grade_pct,
            }
        })
        .collect())
}
