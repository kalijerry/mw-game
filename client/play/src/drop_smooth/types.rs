//! 轻量掉落物同步通道在 `mw-play` 侧的纯数据接收结构。

use mw_world::{ChunkPos, Coord};

/// 轻量掉落物同步通道覆盖的区块范围。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropCoverage {
    /// 覆盖中心区块坐标（64 位）。
    pub center: ChunkPos,
    /// 水平覆盖半径（区块数，`±radius_h`）。
    pub radius_h: u32,
    /// 竖直覆盖半径（区块数，`±radius_v`）。
    pub radius_v: u32,
}

impl DropCoverage {
    /// 判断指定 64 位区块坐标是否位于当前覆盖半径内。
    #[must_use]
    pub fn contains_chunk(&self, pos: ChunkPos) -> bool {
        pos.x.abs_diff(self.center.x) <= u64::from(self.radius_h)
            && pos.y.abs_diff(self.center.y) <= u64::from(self.radius_v)
            && pos.z.abs_diff(self.center.z) <= u64::from(self.radius_h)
    }
}

/// 轻量掉落物通道接收的单条快照或增量记录。
#[derive(Clone, Debug, PartialEq)]
pub struct DropFeedItem {
    /// 掉落物稳定编号。
    pub id: u64,
    /// 外层世界毫米坐标（64 位，用于区块归属与普通世界权威位置）。
    pub pos_mm: [Coord; 3],
    /// 所属参考系内的局部毫米坐标（普通世界等于 `pos_mm`）。
    pub local_pos_mm: [Coord; 3],
    /// 权威线速度（格每秒）。
    pub vel: [f32; 3],
    /// 物品键（例如 `"base:stone"`）。
    pub item: String,
    /// 堆叠数量。
    pub count: u32,
    /// 权威已存活时长（毫秒）。
    pub age_ms: u32,
    /// 剩余拾取冷却时间（毫秒）。
    pub delay_ms: u32,
    /// 运动状态与单步脉冲掩码（低 5 位与 `drop_flags` 对齐）。
    pub flags: u8,
    /// 本步撞击法向速率（格每秒）。
    pub impact_speed: f32,
    /// 所属维度标识。
    pub dim: String,
    /// 所属附着空间编号（`None` 为普通世界）。
    pub space_id: Option<u32>,
    /// 所属参考系标识。
    pub frame: String,
    /// 权威采样时刻（游戏毫秒）。
    pub time_ms: u64,
    /// 单调递增发布版本号。
    pub version: u64,
}

/// 轻量掉落物通道携带的一次性收集或合并事件。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropFeedEvent {
    /// 掉落物被玩家拾取。
    Collected {
        /// 被拾取的掉落物编号。
        id: u64,
        /// 拾取者玩家编号（`0` 表示未知或非玩家源）。
        collector_id: u64,
        /// 拾取时刻的世界坐标（格，64 位浮点）。
        from_pos: [f64; 3],
        /// 物品数字编号（`u32::MAX` 时尝试从本地跟踪表回退）。
        item_id: u32,
        /// 拾取前数量（`0` 时尝试从本地跟踪表回退）。
        count: u32,
    },
    /// 两堆掉落物合并。
    Merged {
        /// 保留的目标堆编号。
        survivor_id: u64,
        /// 被吸收的来源堆编号。
        absorbed_id: u64,
        /// 合并发生的世界坐标（格，64 位浮点）。
        pos: [f64; 3],
    },
}

/// 一帧轻量掉落物同步载荷（支持全量与增量语义）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropFeedFrame {
    /// 是否为全量快照；为 `true` 时移除覆盖范围内未列出的旧条目。
    pub full: bool,
    /// 本帧单调递增版本号。
    pub version: u64,
    /// 本帧权威游戏毫秒时刻。
    pub time_ms: u64,
    /// 本帧覆盖的区块范围（`None` 表示接管全部远端区块）。
    pub coverage: Option<DropCoverage>,
    /// 新增或更新的掉落物记录。
    pub upserts: Vec<DropFeedItem>,
    /// 显式移除的掉落物编号。
    pub removed: Vec<u64>,
    /// 本帧携带的一次性收集/合并事件。
    pub events: Vec<DropFeedEvent>,
}
