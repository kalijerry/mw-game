//! 基地瓶颈总览结构：汇总欠压、断料、满仓堵塞与缺副产排放设备，提供 64 位坐标定位与排序。
//!
//! 纯数据结构与确定性排序逻辑，不依赖世界、渲染或时钟。

/// 世界格子坐标（与 `mw-coord` 一致，固定 64 位有符号整数）。
pub type Coord = i64;

/// 世界三维坐标 `[x, y, z]`。
pub type WorldPos = [Coord; 3];

/// 基地设备瓶颈类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BottleneckKind {
    /// 欠压或供电不足。
    Undervoltage,
    /// 缺少副产排放口导致停机。
    ByproductBlocked,
    /// 输出仓已满堵塞。
    OutputFull,
    /// 原料断供。
    Starved,
}

impl BottleneckKind {
    /// 排序权重，数值越小越优先显示。
    pub fn priority(self) -> u8 {
        match self {
            Self::Undervoltage => 0,
            Self::ByproductBlocked => 1,
            Self::OutputFull => 2,
            Self::Starved => 3,
        }
    }

    /// 供界面或路标使用的稳定分类键。
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Undervoltage => "power.bottleneck.undervoltage",
            Self::ByproductBlocked => "power.bottleneck.byproduct_blocked",
            Self::OutputFull => "power.bottleneck.output_full",
            Self::Starved => "power.bottleneck.starved",
        }
    }
}

/// 一键定位时生成的临时路标数据。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemporaryWaypoint {
    /// 目标世界坐标（64 位 `Coord`）。
    pub pos: WorldPos,
    /// 来源设备编号。
    pub device_id: u64,
    /// 对应瓶颈类型。
    pub kind: BottleneckKind,
    /// 路标文案键。
    pub label_key: &'static str,
}

/// 单条瓶颈记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BottleneckEntry {
    /// 设备稳定编号。
    pub device_id: u64,
    /// 瓶颈类型。
    pub kind: BottleneckKind,
    /// 设备所在世界坐标（64 位 `Coord`）。
    pub pos: WorldPos,
    /// 可选的细分类码（如缺料槽位或供电档位差）。
    pub detail_code: u16,
    /// 首次进入该瓶颈的游戏时刻（毫秒）。
    pub since_ms: u64,
}

impl BottleneckEntry {
    /// 根据当前瓶颈记录生成临时路标数据。
    pub fn waypoint(&self) -> TemporaryWaypoint {
        TemporaryWaypoint {
            pos: self.pos,
            device_id: self.device_id,
            kind: self.kind,
            label_key: self.kind.label_key(),
        }
    }
}

/// 按类型汇总的瓶颈计数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BottleneckCounts {
    /// 欠压数量。
    pub undervoltage: usize,
    /// 缺副产排放数量。
    pub byproduct_blocked: usize,
    /// 满仓堵塞数量。
    pub output_full: usize,
    /// 断料数量。
    pub starved: usize,
}

impl BottleneckCounts {
    /// 全部瓶颈总数。
    pub fn total(&self) -> usize {
        self.undervoltage + self.byproduct_blocked + self.output_full + self.starved
    }
}

/// 基地瓶颈总览表：自动去重并按优先级、持续时长与世界坐标稳定排序。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BottleneckBoard {
    entries: Vec<BottleneckEntry>,
}

impl BottleneckBoard {
    /// 创建空的瓶颈总览表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 由一组记录构建总览表，完成去重与确定性排序。
    pub fn from_entries(entries: impl IntoIterator<Item = BottleneckEntry>) -> Self {
        let mut board = Self::new();
        for entry in entries {
            board.report(entry);
        }
        board
    }

    /// 上报一条瓶颈；同一 `(device_id, kind)` 去重并保留最早的 `since_ms`。
    pub fn report(&mut self, entry: BottleneckEntry) {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.device_id == entry.device_id && e.kind == entry.kind)
        {
            existing.pos = entry.pos;
            existing.detail_code = entry.detail_code;
            existing.since_ms = existing.since_ms.min(entry.since_ms);
        } else {
            self.entries.push(entry);
        }
        self.sort();
    }

    /// 清除指定设备的指定瓶颈，返回是否移除了记录。
    pub fn clear(&mut self, device_id: u64, kind: BottleneckKind) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|e| !(e.device_id == device_id && e.kind == kind));
        self.entries.len() != before
    }

    /// 清除指定设备的全部瓶颈，返回移除条数。
    pub fn clear_device(&mut self, device_id: u64) -> usize {
        let before = self.entries.len();
        self.entries.retain(|e| e.device_id != device_id);
        before - self.entries.len()
    }

    /// 按确定性顺序返回全部瓶颈记录。
    pub fn entries(&self) -> &[BottleneckEntry] {
        &self.entries
    }

    /// 筛选某一类瓶颈记录（保持已排序顺序）。
    pub fn by_kind(&self, kind: BottleneckKind) -> Vec<&BottleneckEntry> {
        self.entries.iter().filter(|e| e.kind == kind).collect()
    }

    /// 统计各类瓶颈数量。
    pub fn counts(&self) -> BottleneckCounts {
        let mut counts = BottleneckCounts::default();
        for entry in &self.entries {
            match entry.kind {
                BottleneckKind::Undervoltage => counts.undervoltage += 1,
                BottleneckKind::ByproductBlocked => counts.byproduct_blocked += 1,
                BottleneckKind::OutputFull => counts.output_full += 1,
                BottleneckKind::Starved => counts.starved += 1,
            }
        }
        counts
    }

    fn sort(&mut self) {
        self.entries.sort_by_key(|e| {
            (
                e.kind.priority(),
                e.since_ms,
                e.pos[0],
                e.pos[1],
                e.pos[2],
                e.device_id,
            )
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_dedups_and_locates_with_64bit_coords() {
        let far_x: Coord = 10_000_000_000;
        let entries = [
            BottleneckEntry {
                device_id: 3,
                kind: BottleneckKind::Starved,
                pos: [far_x, 64, -20],
                detail_code: 0,
                since_ms: 500,
            },
            BottleneckEntry {
                device_id: 1,
                kind: BottleneckKind::OutputFull,
                pos: [12, 70, 34],
                detail_code: 2,
                since_ms: 300,
            },
            BottleneckEntry {
                device_id: 2,
                kind: BottleneckKind::Undervoltage,
                pos: [-far_x, 80, 5],
                detail_code: 1,
                since_ms: 900,
            },
            BottleneckEntry {
                device_id: 4,
                kind: BottleneckKind::ByproductBlocked,
                pos: [0, 64, 0],
                detail_code: 0,
                since_ms: 400,
            },
        ];

        let mut board = BottleneckBoard::from_entries(entries);
        // 重复上报保留更早时间戳
        board.report(BottleneckEntry {
            device_id: 2,
            kind: BottleneckKind::Undervoltage,
            pos: [-far_x, 80, 5],
            detail_code: 3,
            since_ms: 1200,
        });

        let ordered: Vec<BottleneckKind> = board.entries().iter().map(|e| e.kind).collect();
        assert_eq!(
            ordered,
            vec![
                BottleneckKind::Undervoltage,
                BottleneckKind::ByproductBlocked,
                BottleneckKind::OutputFull,
                BottleneckKind::Starved,
            ]
        );
        assert_eq!(board.entries()[0].since_ms, 900);
        assert_eq!(board.entries()[0].detail_code, 3);
        assert_eq!(board.counts().total(), 4);

        let wp = board.by_kind(BottleneckKind::Starved)[0].waypoint();
        assert_eq!(wp.pos, [far_x, 64, -20]);
        assert_eq!(wp.device_id, 3);
        assert_eq!(wp.label_key, "power.bottleneck.starved");

        assert!(board.clear(1, BottleneckKind::OutputFull));
        assert_eq!(board.counts().output_full, 0);
        assert_eq!(board.clear_device(2), 1);
        assert_eq!(board.counts().total(), 2);
    }
}
