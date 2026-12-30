//! 存储介质：种类上限与总量上限分开声明，没有隐藏的种类开销。

use std::collections::{BTreeMap, BTreeSet};

use crate::Key;

/// 资源的计量介质。物品按件，流体按毫升。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Medium {
    /// 物品（按件计量）。
    Item,
    /// 流体（按毫升计量）。
    Fluid,
}

/// 一张介质的两个上限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// 最大可容纳的资源种类数。
    pub kinds: u32,
    /// 最大可容纳的资源总量。
    pub total: u64,
}

/// 盘的最高级别。
pub const MAX_DISK_TIER: u8 = 7;

/// 物品盘 1 至 7 级：12 种起每级翻倍，6,000 件起每级乘 8（七级约 15.7 亿件）。
/// 液盘 1 至 7 级：4 种起每级翻倍，64,000 毫升起每级乘 8（七级约 1,678 万升）。其他级返回 `None`。
pub fn disk_limits(medium: Medium, tier: u8) -> Option<Limits> {
    if !(1..=MAX_DISK_TIER).contains(&tier) {
        return None;
    }
    let n = u32::from(tier) - 1;
    Some(match medium {
        Medium::Item => Limits {
            kinds: 12 << n,
            total: 6_000 * 8u64.pow(n),
        },
        Medium::Fluid => Limits {
            kinds: 4 << n,
            total: 64_000 * 8u64.pow(n),
        },
    })
}

/// 存不进去的原因，直接给玩家看。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// 总量已满。
    TotalFull,
    /// 新种类放不下。
    KindsFull,
    /// 白名单不收。
    NotAllowed,
    /// 只读来源不能写入或取出。
    ReadOnly,
}

/// 一次存入的结果：进了多少，剩下的留在来源，以及原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stored {
    /// 实际接收的数量（开启超量销毁时含销毁部分）。
    pub taken: u64,
    /// 未能全部接收时的原因。
    pub reason: Option<Refusal>,
}

/// 一个存储位置：存储盘，或外部容器的内容。
#[derive(Clone, Debug)]
pub struct Store {
    /// 仅接纳的介质类型。
    pub medium: Medium,
    /// 种类数与总量上限。
    pub limits: Limits,
    /// 存取优先级（范围 `-9..=9`）。
    pub priority: i8,
    /// 允许存入的资源白名单；`None` 表示不限。
    pub whitelist: Option<BTreeSet<Key>>,
    /// 是否只读（不可写入或取出）。
    pub read_only: bool,
    /// 装满后继续收下同种资源并销毁多出的部分。默认关。
    pub void_overflow: bool,
    contents: BTreeMap<Key, u64>,
    /// 各种数量之和，随存取更新。
    used: u64,
}

impl Store {
    /// 创建一个空的存储位置。
    pub fn new(medium: Medium, limits: Limits) -> Self {
        Self {
            medium,
            limits,
            priority: 0,
            whitelist: None,
            read_only: false,
            void_overflow: false,
            contents: BTreeMap::new(),
            used: 0,
        }
    }

    /// 按介质与盘级别创建存储盘；级别不在 `1..=MAX_DISK_TIER` 时返回 `None`。
    pub fn disk(medium: Medium, tier: u8) -> Option<Self> {
        disk_limits(medium, tier).map(|l| Self::new(medium, l))
    }

    /// 优先级限定在 -9 至 9。
    pub fn with_priority(mut self, p: i8) -> Self {
        self.priority = p.clamp(-9, 9);
        self
    }

    /// 设置允许存入的资源白名单。
    pub fn with_whitelist(mut self, keys: impl IntoIterator<Item = Key>) -> Self {
        self.whitelist = Some(keys.into_iter().collect());
        self
    }

    /// 当前已占用的总量。
    pub fn used(&self) -> u64 {
        self.used
    }

    /// 当前已存放的资源种类数。
    pub fn kinds(&self) -> u32 {
        self.contents.len() as u32
    }

    /// 查询某种资源的当前存量。
    pub fn count(&self, key: Key) -> u64 {
        self.contents.get(&key).copied().unwrap_or(0)
    }

    /// 按编号升序遍历当前非零存量条目。
    pub fn contents(&self) -> impl Iterator<Item = (Key, u64)> + '_ {
        self.contents.iter().map(|(&k, &n)| (k, n))
    }

    /// 还能不能往里送：有空位，或开着超量销毁。没有容量的位置不销毁任何东西。
    pub fn has_space(&self) -> bool {
        self.used < self.limits.total || (self.void_overflow && self.limits.total > 0)
    }

    /// 能收下多少（开着超量销毁时包括要销毁的部分）。不改变内容。
    pub fn room_for(&self, key: Key, n: u64) -> Stored {
        if self.read_only {
            return Stored {
                taken: 0,
                reason: Some(Refusal::ReadOnly),
            };
        }
        if self.whitelist.as_ref().is_some_and(|w| !w.contains(&key)) {
            return Stored {
                taken: 0,
                reason: Some(Refusal::NotAllowed),
            };
        }
        if !self.contents.contains_key(&key) && self.kinds() >= self.limits.kinds {
            return Stored {
                taken: 0,
                reason: Some(Refusal::KindsFull),
            };
        }
        let taken = if self.void_overflow && self.limits.total > 0 {
            n
        } else {
            n.min(self.limits.total.saturating_sub(self.used()))
        };
        Stored {
            taken,
            reason: (taken < n).then_some(Refusal::TotalFull),
        }
    }

    /// 尝试存入至多 `n` 单位该资源；开启超量销毁时超出部分不入账但计为已接收。
    pub fn insert(&mut self, key: Key, n: u64) -> Stored {
        let out = self.room_for(key, n);
        // 超出容量的部分算收下了，但不入账。
        let kept = out.taken.min(self.limits.total.saturating_sub(self.used));
        if kept > 0 {
            *self.contents.entry(key).or_insert(0) += kept;
            self.used += kept;
        }
        out
    }

    /// 读档时把存下的内容原样装回，不查容量、名单和只读：这些东西本来就在里面。
    pub fn restore(&mut self, key: Key, n: u64) {
        if n > 0 {
            *self.contents.entry(key).or_insert(0) += n;
            self.used = self.used.saturating_add(n);
        }
    }

    /// 取出至多 `n`。只读来源取不出。
    pub fn extract(&mut self, key: Key, n: u64) -> u64 {
        if self.read_only {
            return 0;
        }
        let Some(have) = self.contents.get_mut(&key) else {
            return 0;
        };
        let got = n.min(*have);
        *have -= got;
        self.used -= got;
        if *have == 0 {
            self.contents.remove(&key);
        }
        got
    }
}
