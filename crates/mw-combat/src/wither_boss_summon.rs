//! 凋蚀首领 T 字魂土 + 3 枚焦骨头骨召唤结构定义与校验（纯整数、64 位 `Coord`）。

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// T 字召唤结构中各格子的方块类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SummonMaterial {
    /// 空气或悬空位置。
    Empty,
    /// 魂土方块。
    SoulSoil,
    /// 焦骨头骨方块。
    ScorchedSkull,
    /// 其他无关方块。
    Other,
}

/// T 字召唤结构的水平朝向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SummonOrientation {
    /// 横臂沿 X 轴展开。
    AlongX,
    /// 横臂沿 Z 轴展开。
    AlongZ,
}

/// T 字召唤结构快照（4 格魂土、3 枚焦骨头骨、两侧悬空 2 格）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WitherSummonPattern {
    /// T 字底座中心坐标。
    pub base_pos: [Coord; 3],
    /// 横臂水平朝向。
    pub orientation: SummonOrientation,
    /// 竖干底部方块。
    pub stem_bottom: SummonMaterial,
    /// 竖干顶部方块。
    pub stem_top: SummonMaterial,
    /// 左侧横臂方块。
    pub arm_left: SummonMaterial,
    /// 右侧横臂方块。
    pub arm_right: SummonMaterial,
    /// 左侧头骨方块。
    pub skull_left: SummonMaterial,
    /// 中央头骨方块。
    pub skull_center: SummonMaterial,
    /// 右侧头骨方块。
    pub skull_right: SummonMaterial,
    /// 底座左侧应悬空的方块。
    pub wing_air_left: SummonMaterial,
    /// 底座右侧应悬空的方块。
    pub wing_air_right: SummonMaterial,
}

/// T 字召唤结构中各格子的偏移表（相对 `base_pos`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WitherSummonOffsets {
    /// 4 格魂土相对偏移。
    pub soul_soil: [[Coord; 3]; 4],
    /// 3 枚焦骨头骨相对偏移。
    pub skulls: [[Coord; 3]; 3],
    /// 2 格必须悬空的相对偏移。
    pub required_empty: [[Coord; 3]; 2],
}

/// 返回相对 `base_pos` 的魂土、头骨与悬空偏移表。
pub const fn wither_summon_offsets(orientation: SummonOrientation) -> WitherSummonOffsets {
    let (dx, dz) = match orientation {
        SummonOrientation::AlongX => (1, 0),
        SummonOrientation::AlongZ => (0, 1),
    };
    WitherSummonOffsets {
        soul_soil: [[0, 0, 0], [0, 1, 0], [-dx, 1, -dz], [dx, 1, dz]],
        skulls: [[-dx, 2, -dz], [0, 2, 0], [dx, 2, dz]],
        required_empty: [[-dx, 0, -dz], [dx, 0, dz]],
    }
}

/// 校验 T 字召唤结构；合法时返回首领生成中心（`base_pos` 上移 1 格）。
pub fn validate_wither_summon(p: WitherSummonPattern) -> Option<[Coord; 3]> {
    let soil = [p.stem_bottom, p.stem_top, p.arm_left, p.arm_right];
    let skulls = [p.skull_left, p.skull_center, p.skull_right];
    let ok = soil.into_iter().all(|m| m == SummonMaterial::SoulSoil)
        && skulls
            .into_iter()
            .all(|m| m == SummonMaterial::ScorchedSkull)
        && p.wing_air_left == SummonMaterial::Empty
        && p.wing_air_right == SummonMaterial::Empty;
    ok.then_some([p.base_pos[0], p.base_pos[1].checked_add(1)?, p.base_pos[2]])
}
