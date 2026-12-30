//! 勘测图层核心模型：场地键、知识等级、实测读数、确定性合并与哈希。

use crate::vein_meta::{merge_vein_meta, VeinMeta};
use std::collections::BTreeMap;

/// 可被勘测与记录的场地类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SiteKind {
    /// 矿床。
    Deposit,
    /// 地下流体田。
    FluidField,
    /// 遗迹。
    Ruin,
}
/// 场地唯一键（类型与三维方块坐标）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SiteKey {
    /// 场地类型。
    pub kind: SiteKind,
    /// 场地世界坐标 `[x, y, z]`。
    pub pos: [i64; 3],
}

/// 等级 3 实测取得的剩余储量读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// 剩余储量（矿床为块数，流体田为千分比 `0..=1000`）。
    pub remaining: u32,
    /// 取得该读数的游戏毫秒时间戳。
    pub at_ms: u64,
}
/// 玩家勘测图层中单个场地的知识条目。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// 知识等级（`0..=3`；超过 3 在规范化时视为默认空条目）。
    pub level: u8,
    /// 实测读数（仅 `level == 3` 时保留）。
    pub reading: Option<Reading>,
    /// 可选矿脉形态与深度切片摘要（`level >= 1` 时保留，兼容旧存档）。
    pub vein_meta: Option<VeinMeta>,
}

impl Entry {
    fn normalized(self) -> Self {
        if self.level > 3 {
            return Self::default();
        }
        Self {
            level: self.level,
            reading: if self.level == 3 { self.reading } else { None },
            vein_meta: if self.level >= 1 {
                self.vein_meta.and_then(VeinMeta::normalized)
            } else {
                None
            },
        }
    }
}

/// 先丢弃低等级项携带的读数与非法元数据，再独立取等级、读数与矿脉元数据合并值。
/// 读数先比较时刻，时刻相同取剩余较少者；矿脉元数据满足交换律、结合律与幂等性。
pub fn merge_entry(a: &Entry, b: &Entry) -> Entry {
    let (a, b) = (a.normalized(), b.normalized());
    let reading = a
        .reading
        .into_iter()
        .chain(b.reading)
        .max_by_key(|r| (r.at_ms, std::cmp::Reverse(r.remaining)));
    let level = a.level.max(b.level);
    Entry {
        level,
        reading,
        vein_meta: (level >= 1)
            .then(|| merge_vein_meta(a.vein_meta, b.vein_meta))
            .flatten(),
    }
}

/// 单个玩家的勘测图层，按 [`SiteKey`] 升序保存已知条目。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layer {
    pub(crate) entries: BTreeMap<SiteKey, Entry>,
}

impl Layer {
    /// 规范化并合并写入一条勘测条目（流体田读数上限钳制为千分比 `1000`）。
    pub fn record(&mut self, k: SiteKey, e: Entry) {
        let mut e = e.normalized();
        if k.kind == SiteKind::FluidField {
            if let Some(reading) = &mut e.reading {
                reading.remaining = reading.remaining.min(1000);
            }
        }
        self.entries
            .entry(k)
            .and_modify(|prev| *prev = merge_entry(prev, &e))
            .or_insert(e);
    }
    /// 查询指定场地的勘测条目。
    pub fn get(&self, k: &SiteKey) -> Option<&Entry> {
        self.entries.get(k)
    }
    /// 将另一图层的全部条目按合并规则并入当前图层。
    pub fn merge(&mut self, other: &Layer) {
        for (&k, &e) in &other.entries {
            self.record(k, e);
        }
    }
    /// 看见露头、读到位置档案等发现事件，只揭示位置与主矿。
    pub fn discover(&mut self, k: SiteKey) {
        self.record(
            k,
            Entry {
                level: 1,
                reading: None,
                vein_meta: None,
            },
        );
    }
    /// 写入带可选矿脉元数据与读数的勘测条目（自动规范化与 CRDT 合并）。
    pub fn record_meta(
        &mut self,
        k: SiteKey,
        level: u8,
        vein_meta: VeinMeta,
        reading: Option<Reading>,
    ) {
        self.record(
            k,
            Entry {
                level,
                reading,
                vein_meta: Some(vein_meta),
            },
        );
    }
    /// 返回规范化编码后的确定性 FNV-1a 64 位哈希（供单机与服务端同源校验）。
    pub fn layer_hash(&self) -> u64 {
        let bytes = self.to_scroll(0);
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }
    /// 记录矿床开采事件：仅处理 [`SiteKind::Deposit`]，至少发现到等级 1，并在 `at_ms` 不早于现有读数时将剩余量减 1 并更新时间戳。
    pub fn on_mined(&mut self, k: SiteKey, at_ms: u64) {
        if k.kind != SiteKind::Deposit {
            return;
        }
        self.discover(k);
        if let Some(r) = self.entries.get_mut(&k).and_then(|e| e.reading.as_mut()) {
            // 更早的开采已包含在较新的实测读数中。
            if at_ms >= r.at_ms {
                r.remaining = r.remaining.saturating_sub(1);
                r.at_ms = at_ms;
            }
        }
    }
    /// 判断指定场地的实测读数剩余量是否为 `0`。
    pub fn depleted(&self, k: &SiteKey) -> bool {
        self.get(k)
            .and_then(|e| e.reading)
            .is_some_and(|r| r.remaining == 0)
    }
    /// 统计指定类型中知识等级不低于 `level` 的场地数量。
    pub fn count_at_least(&self, kind: SiteKind, level: u8) -> usize {
        self.entries
            .iter()
            .filter(|(k, e)| k.kind == kind && e.level >= level)
            .count()
    }
    /// 返回知识等级不低于 2 的全部矿床键，供开采器筛选。
    pub fn eligible_for_extractor(&self) -> Vec<SiteKey> {
        self.entries
            .iter()
            .filter(|(k, e)| k.kind == SiteKind::Deposit && e.level >= 2)
            .map(|(&k, _)| k)
            .collect()
    }
}
