//! 方块、生物与掉落物的状态检查快照与改动来源环形缓冲。
//!
//! 复用于服务端权威提交处、客户端 F3+I 钉住面板与调试器窗口。
//! 世界坐标统一用 `i64`（与 `Coord` 一致），不含锁与墙钟；
//! 二进制格式见 [`encode_snapshot`] / [`decode_snapshot`]，给 AI 读的 `mw-diag/1` 文本见 [`report`]。

pub use crate::history_codec::{
    decode_snapshot, decode_target, encode_snapshot, encode_target, MAX_DETAIL_BYTES,
    MAX_EXTRA_FIELDS, MAX_HISTORY_PER_SNAPSHOT, MAX_STATE_LINES, VERSION,
};
pub use crate::history_text::{append_sections, report};
use std::collections::VecDeque;

/// 改动来源环形缓冲默认容量。
pub const DEFAULT_HISTORY_CAPACITY: usize = 1024;

/// 一次检查或一条改动记录指向的对象。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HistoryTarget {
    /// 世界方块格（64 位 `Coord`）。
    Block([i64; 3]),
    /// 生物或一般实体编号。
    Entity(u64),
    /// 掉落物编号。
    Drop(u64),
}

impl HistoryTarget {
    /// `mw-diag/1` 里的短类型名。
    pub const fn kind_code(self) -> &'static str {
        match self {
            Self::Block(_) => "block",
            Self::Entity(_) => "mob",
            Self::Drop(_) => "drop",
        }
    }

    /// 方块格坐标的紧凑文本 `(x,y,z)`；非方块返回 `None`。
    pub fn pos_text(self) -> Option<String> {
        match self {
            Self::Block([x, y, z]) => Some(format!("({x},{y},{z})")),
            Self::Entity(_) | Self::Drop(_) => None,
        }
    }
}

/// 导致方块或实体变化的来源分类。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeCause {
    /// 玩家操作（编号与线上操作号）。
    Player {
        /// 玩家编号。
        player: u64,
        /// 线上操作号。
        op: u64,
    },
    /// 机器改动（产出、外观或拆毁回退）。
    Machine {
        /// 机器所在格坐标（64 位 `Coord`）。
        pos: [i64; 3],
        /// 动作分类（如 `output`、`look`、`clear`）。
        kind: String,
    },
    /// 爆炸改动；`owner == 0` 表示信号或系统触发。
    Blast {
        /// 点火玩家编号；0 表示非玩家触发。
        owner: u64,
    },
    /// 流体（如淹没弹坑或流动扩散）。
    Fluid,
    /// 物理或自然过程（重力、融雪、树叶枯萎等）。
    Physics,
    /// 其他服务端系统（写者标签号）。
    System {
        /// 系统写者短号或标识。
        tag: u16,
    },
}

impl ChangeCause {
    /// `mw-diag/1` 里的稳定原因名。
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Player { .. } => "player",
            Self::Machine { .. } => "machine",
            Self::Blast { .. } => "blast",
            Self::Fluid => "fluid",
            Self::Physics => "physics",
            Self::System { .. } => "system",
        }
    }
}

/// 一条已提交的改动来源记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeRecord {
    /// 单调递增序号。
    pub seq: u64,
    /// 发生时的游戏毫秒时钟。
    pub game_ms: u64,
    /// 被改动的方块或实体。
    pub target: HistoryTarget,
    /// 改动来源。
    pub cause: ChangeCause,
    /// 简短补充说明（如 `place base:stone` 或 `item:iron_ingot x1`）。
    pub detail: String,
}

/// 固定大小的改动来源环形缓冲，只在提交处写入。
#[derive(Clone, Debug)]
pub struct ChangeRing {
    cap: usize,
    next_seq: u64,
    entries: VecDeque<ChangeRecord>,
}

impl Default for ChangeRing {
    fn default() -> Self {
        Self::new(DEFAULT_HISTORY_CAPACITY)
    }
}

impl ChangeRing {
    /// 创建指定容量的环形缓冲；容量至少为 1。
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            cap,
            next_seq: 1,
            entries: VecDeque::with_capacity(cap.min(DEFAULT_HISTORY_CAPACITY)),
        }
    }

    /// 缓冲容量上限。
    pub fn capacity(&self) -> usize {
        self.cap
    }

    /// 当前保存的记录数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 清空全部记录，序号保持单调递增。
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// 追加一条已提交的改动；超过容量时淘汰最旧记录。
    pub fn push(
        &mut self,
        game_ms: u64,
        target: HistoryTarget,
        cause: ChangeCause,
        detail: impl Into<String>,
    ) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        if self.entries.len() == self.cap {
            self.entries.pop_front();
        }
        let mut detail = detail.into();
        truncate_utf8(&mut detail, MAX_DETAIL_BYTES);
        self.entries.push_back(ChangeRecord {
            seq,
            game_ms,
            target,
            cause,
            detail,
        });
        seq
    }

    /// 按目标查最近 `limit` 条记录（最新的在前）。
    pub fn for_target(&self, target: HistoryTarget, limit: usize) -> Vec<ChangeRecord> {
        if limit == 0 {
            return Vec::new();
        }
        self.entries
            .iter()
            .rev()
            .filter(|r| r.target == target)
            .take(limit)
            .cloned()
            .collect()
    }

    /// 取最近 `limit` 条记录（最新的在前）。
    pub fn recent(&self, limit: usize) -> Vec<ChangeRecord> {
        if limit == 0 {
            return Vec::new();
        }
        self.entries.iter().rev().take(limit).cloned().collect()
    }
}

/// 生物实时检查状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MobInspect {
    /// 生物编号。
    pub id: u64,
    /// 稳定种类名（如 `base:mob_wanderer`）。
    pub kind: String,
    /// 当前位置（毫米，64 位 `Coord`）。
    pub pos_mm: [i64; 3],
    /// 当前速度（毫米每秒）。
    pub vel_mm_s: [i32; 3],
    /// 当前生命值（战斗宿主可用时）。
    pub hp: Option<u32>,
    /// 最大生命值（战斗宿主可用时）。
    pub max_hp: Option<u32>,
    /// 距离下次出手剩余冷却（毫秒）。
    pub cooldown_left_ms: Option<u32>,
    /// 当前锁定目标描述（如 `p1` 或 `none`）。
    pub target: Option<String>,
    /// 是否处于倒地姿态。
    pub down: bool,
    /// 服务端维护的受伤序号。
    pub hurt_seq: u16,
    /// 附加键值状态。
    pub extra: Vec<(String, String)>,
}

/// 掉落物实时检查状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DropInspect {
    /// 掉落物编号。
    pub id: u64,
    /// 物品编号。
    pub item: u32,
    /// 稳定物品键或显示名。
    pub item_name: String,
    /// 堆叠数量。
    pub count: u32,
    /// 当前位置（毫米，64 位 `Coord`）。
    pub pos_mm: [i64; 3],
    /// 已存在时长（毫秒）。
    pub age_ms: u64,
    /// 剩余拾取冷却（毫秒）。
    pub pickup_delay_ms: u64,
}

/// 一次检查请求的完整返回快照（状态 + 最近改动来源）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InspectSnapshot {
    /// 被检查的目标。
    pub target: HistoryTarget,
    /// 采样时的游戏毫秒时钟。
    pub game_ms: u64,
    /// 通用状态键值行（方块名、区块修订、机器摘要等）。
    pub state_lines: Vec<(String, String)>,
    /// 目标是生物时的详细状态。
    pub mob: Option<MobInspect>,
    /// 目标是掉落物时的详细状态。
    pub drop: Option<DropInspect>,
    /// 最近相关改动记录（最新的在前）。
    pub history: Vec<ChangeRecord>,
}

impl InspectSnapshot {
    /// 造一份基础空快照。
    pub fn new(target: HistoryTarget, game_ms: u64) -> Self {
        Self {
            target,
            game_ms,
            state_lines: Vec::new(),
            mob: None,
            drop: None,
            history: Vec::new(),
        }
    }
}

pub(crate) fn truncate_utf8(s: &mut String, max_bytes: usize) {
    if s.len() <= max_bytes {
        return;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s.truncate(end);
}
