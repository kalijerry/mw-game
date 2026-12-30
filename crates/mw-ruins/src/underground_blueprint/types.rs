//! 地下与考古遗迹蓝图的方块语义角色与方块条目定义。

use mw_world::Coord;

/// 地下蓝图方块在结构中的语义角色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UndergroundRole {
    /// 地基、路面或楼板。
    Foundation,
    /// 墙体、顶板、立柱或围栏外壳。
    Shell,
    /// 刷怪笼或试炼刷怪笼锚点。
    SpawnerAnchor,
    /// 战利品宝箱槽位。
    LootChest,
    /// 试炼宝库槽位。
    Vault,
    /// 可疑沙块或可疑砂砾考古节点。
    SuspiciousNode,
    /// 轨道、蛛网、照明或装饰细节方块。
    Detail,
}

/// 一个已完成旋转与世界坐标映射的确定性地下蓝图方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UndergroundBlueprintBlock {
    /// 方块世界 X 坐标。
    pub x: Coord,
    /// 方块世界 Y 坐标。
    pub y: Coord,
    /// 方块世界 Z 坐标。
    pub z: Coord,
    /// 蓝图方块 ID。
    pub block_id: &'static str,
    /// 方块在结构中的语义角色。
    pub role: UndergroundRole,
    /// 若为宝箱或宝库槽位，则记录关联战利品表 ID。
    pub loot_table: Option<&'static str>,
}
