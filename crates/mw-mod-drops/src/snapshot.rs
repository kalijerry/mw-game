//! 掉落物系统对外的事件与只读快照类型。

use mw_drops::{DropLocation, DropMerged};
use std::collections::BTreeMap;

/// 单次玩家靠近拾取掉落物后向同刻后续阶段发出的事件。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropCollected {
    /// 被拾取的掉落物稳定编号（旧存档回填为 `0`）。
    pub drop_id: u64,
    /// 拾取该掉落物的玩家编号（文本命令或旧存档回填为 `0`）。
    pub collector_id: u64,
    /// 拾取前掉落物所在位置，单位格（旧存档回填为 `[0.0; 3]`）。
    pub from_pos: [f64; 3],
    /// 拾取到的物品编号。
    pub item: u32,
    /// 实际拾取的数量。
    pub count: u32,
}

/// 单个世界掉落物的只读视图。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropView {
    /// 掉落物稳定编号。
    pub id: u64,
    /// 当前位置，单位米。
    pub pos: [f64; 3],
    /// 当前速度，单位米每秒。
    pub vel: [f32; 3],
    /// 物品编号。
    pub item: u32,
    /// 原存档中的数据号（0 表示无数据）。没有原始数据表的宿主不能将它当作普通物品拾取。
    pub data: u32,
    /// 堆叠数量。
    pub count: u32,
    /// 已存在时长，单位秒。
    pub age: f32,
    /// 剩余拾取冷却时间，单位秒。
    pub delay: f32,
    /// 运行期运动状态标志位（与 `mw_drops::FLAG_*` 逐位对齐）。
    pub flags: u8,
    /// 当前调度步累计的最大撞击法向速率，单位格每秒。
    pub impact_speed: f32,
}

/// 世界掉落物系统可跨线程读取的只读快照。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropsSnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 当前世界中的掉落物堆数量。
    pub drop_count: usize,
    /// 自开局或读档以来累计生成的物品总件数。
    pub total_spawned: u64,
    /// 自开局或读档以来累计被拾取的物品总件数。
    pub total_picked: u64,
    /// 当前全部掉落物视图，按编号升序排列。
    pub drops: Vec<DropView>,
    /// 非普通世界掉落物的空间归属表（稀疏：未列出的堆位于普通世界默认空间）。
    pub locs: BTreeMap<u64, DropLocation>,
    /// 单调递增的瞬态事件序号（不落盘）。
    pub event_seq: u64,
    /// 近期滑动窗口内的拾取事件（`(event_seq, event)`，不落盘）。
    pub recent_collected: Vec<(u64, DropCollected)>,
    /// 近期滑动窗口内的合并事件（`(event_seq, event)`，不落盘）。
    pub recent_merged: Vec<(u64, DropMerged)>,
}

impl DropsSnapshot {
    /// 查询掉落物所属维度、附着空间与参考系；默认普通世界。
    pub fn location_of(&self, id: u64) -> DropLocation {
        self.locs
            .get(&id)
            .cloned()
            .unwrap_or_else(DropLocation::overworld)
    }
}
