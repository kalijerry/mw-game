use crate::vein_meta::{merge_vein_meta, VeinMeta};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SiteKind {
    Deposit,
    FluidField,
    Ruin,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SiteKey {
    pub kind: SiteKind,
    pub pos: [i64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub remaining: u32,
    pub at_ms: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub level: u8,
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layer {
    pub(crate) entries: BTreeMap<SiteKey, Entry>,
}

impl Layer {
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
    pub fn get(&self, k: &SiteKey) -> Option<&Entry> {
        self.entries.get(k)
    }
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
    pub fn depleted(&self, k: &SiteKey) -> bool {
        self.get(k)
            .and_then(|e| e.reading)
            .is_some_and(|r| r.remaining == 0)
    }
    pub fn count_at_least(&self, kind: SiteKind, level: u8) -> usize {
        self.entries
            .iter()
            .filter(|(k, e)| k.kind == kind && e.level >= level)
            .count()
    }
    pub fn eligible_for_extractor(&self) -> Vec<SiteKey> {
        self.entries
            .iter()
            .filter(|(k, e)| k.kind == SiteKind::Deposit && e.level >= 2)
            .map(|(&k, _)| k)
            .collect()
    }
}
