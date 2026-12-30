//! 地表与海洋结构蓝图的基础类型、区块边长常量与 4 向旋转辅助函数。

use mw_world::Coord;

/// 水平区块边长（世界格）。
pub const BLUEPRINT_CHUNK_SIZE: Coord = 16;

/// 蓝图方块在结构中的语义角色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlueprintRole {
    /// 地基、基座或地下室地板。
    Foundation,
    /// 外壳、墙体、屋顶或柱架。
    Shell,
    /// 绑定战利品表 ID 的宝箱槽位。
    LootChest,
    /// 关键机关、标识点或功能核心。
    Marker,
}

/// 一个已完成旋转与世界坐标映射的确定性蓝图方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlueprintBlock {
    /// 方块世界 X 坐标。
    pub x: Coord,
    /// 方块世界 Y 坐标。
    pub y: Coord,
    /// 方块世界 Z 坐标。
    pub z: Coord,
    /// 蓝图方块 ID。
    pub block_id: &'static str,
    /// 方块在结构中的语义角色。
    pub role: BlueprintRole,
    /// 若为战利品箱槽位，则记录关联战利品表 ID。
    pub loot_table: Option<&'static str>,
}

/// 将未旋转尺寸 `(sx, sz)` 内的局部 `(lx, lz)` 顺时针旋转 `rotation % 4` 次。
pub const fn rotate_local_xz(
    sx: Coord,
    sz: Coord,
    lx: Coord,
    lz: Coord,
    rot: u8,
) -> (Coord, Coord) {
    match rot % 4 {
        0 => (lx, lz),
        1 => (sz - 1 - lz, lx),
        2 => (sx - 1 - lx, sz - 1 - lz),
        _ => (lz, sx - 1 - lx),
    }
}
