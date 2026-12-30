//! 数据包确定性内容摘要、摘要对比与冲突检测结构。
//!
//! 使用纯 Rust FNV-1a 64 位哈希（按排序后的规范序列喂入字节），
//! 不引入外部依赖、不依赖随机种子或墙钟时间。

use std::collections::BTreeSet;

use crate::datapack::{DataPack, DataPackEntry, ResourceCategory};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

struct Fnv64(u64);

impl Fnv64 {
    fn new() -> Self {
        Self(FNV_OFFSET_BASIS)
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_str(&mut self, value: &str) {
        self.write_u64(value.len() as u64);
        self.write_bytes(value.as_bytes());
    }

    fn finish(self) -> u64 {
        self.0
    }
}

/// 数据包或重载计划的确定性 64 位内容摘要。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackDigest(pub u64);

impl PackDigest {
    /// 计算单条资源记录的内容摘要。
    #[must_use]
    pub fn of_entry(entry: &DataPackEntry) -> Self {
        let mut h = Fnv64::new();
        h.write_str(entry.category.word());
        h.write_str(&entry.id);
        h.write_str(&entry.payload);
        Self(h.finish())
    }

    /// 计算完整数据包的规范化摘要（与条目输入顺序无关）。
    #[must_use]
    pub fn of_pack(pack: &DataPack) -> Self {
        let mut h = Fnv64::new();
        h.write_str(&pack.manifest.id);
        h.write_u32(pack.manifest.format_version);
        h.write_bytes(&[u8::from(pack.manifest.enabled)]);
        h.write_str(&pack.manifest.description);
        for cat in &pack.manifest.categories {
            h.write_str(cat.word());
        }
        let mut entries: Vec<&DataPackEntry> = pack.entries.iter().collect();
        entries.sort_by(|a, b| (a.category, a.id.as_str()).cmp(&(b.category, b.id.as_str())));
        h.write_u64(entries.len() as u64);
        for entry in entries {
            h.write_u64(Self::of_entry(entry).0);
        }
        Self(h.finish())
    }

    /// 返回原始 64 位摘要值。
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }

    /// 格式化为 16 位小写十六进制字符串。
    #[must_use]
    pub fn to_hex(self) -> String {
        format!("{:016x}", self.0)
    }

    pub(super) fn combine_summaries<'a>(summaries: impl Iterator<Item = &'a PackSummary>) -> Self {
        let mut h = Fnv64::new();
        for s in summaries {
            h.write_str(&s.id);
            h.write_u32(s.format_version);
            h.write_bytes(&[u8::from(s.enabled)]);
            h.write_u64(s.digest.0);
        }
        Self(h.finish())
    }
}

/// 面向差量规划与客户端同步的单个数据包展示型摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackSummary {
    /// 数据包唯一标识符。
    pub id: String,
    /// 清单格式版本号。
    pub format_version: u32,
    /// 当前是否启用。
    pub enabled: bool,
    /// 声明的资源分类集合。
    pub categories: BTreeSet<ResourceCategory>,
    /// 该包包含的资源条目总数。
    pub entry_count: usize,
    /// 该包当前内容的确定性摘要。
    pub digest: PackDigest,
}

impl PackSummary {
    /// 从完整数据包构造摘要。
    #[must_use]
    pub fn from_pack(pack: &DataPack) -> Self {
        Self {
            id: pack.manifest.id.clone(),
            format_version: pack.manifest.format_version,
            enabled: pack.manifest.enabled,
            categories: pack.manifest.categories.clone(),
            entry_count: pack.entries.len(),
            digest: PackDigest::of_pack(pack),
        }
    }
}

/// 单个数据包在新旧快照之间的变更类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PackChangeKind {
    /// 新增数据包。
    Added,
    /// 移除数据包。
    Removed,
    /// 内容摘要发生变化（启用状态不变）。
    Modified,
    /// 启用状态与内容均未变化。
    Unchanged,
    /// 从禁用切换为启用。
    Enabled,
    /// 从启用切换为禁用。
    Disabled,
}

/// 单个数据包在新旧状态对比中的差量记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackDiff {
    /// 数据包 ID。
    pub pack_id: String,
    /// 变更类型。
    pub kind: PackChangeKind,
    /// 旧摘要（新增时为 `None`）。
    pub old_digest: Option<PackDigest>,
    /// 新摘要（移除时为 `None`）。
    pub new_digest: Option<PackDigest>,
    /// 旧条目数量。
    pub old_entries: usize,
    /// 新条目数量。
    pub new_entries: usize,
}

/// 多个启用数据包声明了同一 `(分类, 条目 ID)` 时的覆盖冲突记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryConflict {
    /// 发生冲突的资源分类。
    pub category: ResourceCategory,
    /// 发生冲突的条目标识符。
    pub entry_id: String,
    /// 声明该条目的全部启用包 ID（按加载顺序，低 -> 高优先级）。
    pub pack_ids: Vec<String>,
    /// 最终胜出的最高优先级包 ID。
    pub winner: String,
}

/// 规划器生成的单步原子加载动作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReloadAction {
    /// 卸载旧包或被禁用的包。
    Unload {
        /// 目标数据包 ID。
        pack_id: String,
    },
    /// 首次加载新启用包。
    Load {
        /// 目标数据包 ID。
        pack_id: String,
    },
    /// 重载内容已变更的启用包。
    Reload {
        /// 目标数据包 ID。
        pack_id: String,
    },
    /// 保持未变更的启用包。
    Keep {
        /// 目标数据包 ID。
        pack_id: String,
    },
}

pub(super) fn compute_diffs(
    old_map: &std::collections::BTreeMap<String, PackSummary>,
    new_map: &std::collections::BTreeMap<String, PackSummary>,
) -> Vec<PackDiff> {
    let mut ids: BTreeSet<&str> = BTreeSet::new();
    ids.extend(old_map.keys().map(String::as_str));
    ids.extend(new_map.keys().map(String::as_str));

    ids.into_iter()
        .map(|id| {
            let (old, new) = (old_map.get(id), new_map.get(id));
            let kind = match (old, new) {
                (None, Some(_)) => PackChangeKind::Added,
                (Some(_), None) => PackChangeKind::Removed,
                (Some(o), Some(n)) if !o.enabled && n.enabled => PackChangeKind::Enabled,
                (Some(o), Some(n)) if o.enabled && !n.enabled => PackChangeKind::Disabled,
                (Some(o), Some(n)) if o.digest != n.digest => PackChangeKind::Modified,
                (Some(_), Some(_)) => PackChangeKind::Unchanged,
                (None, None) => unreachable!(),
            };
            PackDiff {
                pack_id: id.to_owned(),
                kind,
                old_digest: old.map(|s| s.digest),
                new_digest: new.map(|s| s.digest),
                old_entries: old.map_or(0, |s| s.entry_count),
                new_entries: new.map_or(0, |s| s.entry_count),
            }
        })
        .collect()
}

pub(super) fn detect_conflicts(ordered: &[&DataPack]) -> Vec<EntryConflict> {
    let mut providers: std::collections::BTreeMap<(ResourceCategory, String), Vec<String>> =
        std::collections::BTreeMap::new();
    for pack in ordered {
        for entry in &pack.entries {
            let list = providers
                .entry((entry.category, entry.id.clone()))
                .or_default();
            if list.last().map(String::as_str) != Some(pack.manifest.id.as_str()) {
                list.push(pack.manifest.id.clone());
            }
        }
    }
    providers
        .into_iter()
        .filter_map(|((category, entry_id), pack_ids)| {
            (pack_ids.len() > 1).then(|| {
                let winner = pack_ids.last().cloned().unwrap_or_default();
                EntryConflict {
                    category,
                    entry_id,
                    pack_ids,
                    winner,
                }
            })
        })
        .collect()
}
