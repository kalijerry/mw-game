//! 多矿种货单：按物品键确定性地记录外域矿石与货舱装载量。
//!
//! 既有 [`crate::freight::Pod::cargo`] 与 [`crate::freight::Freight::hold`] 仍保持
//! 无类型 `u32` 标量语义与存档格式。本模块提供可与标量总量核对的 [`CargoManifest`]，
//! 供多矿种装卸与远外域阶梯货运规则使用。

use std::collections::BTreeMap;
use std::fmt;

/// 远外域与深域常见矿种物品键。
pub const KNOWN_ORES: [&str; 4] = [
    "ore_tungsten",
    "ore_uranium",
    "ore_titanium",
    "ore_platinum",
];

/// 货单操作或校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestError {
    /// 物品键为空或仅含空白字符。
    InvalidItem {
        /// 传入的物品键。
        item: String,
    },
    /// 装入后总量或单项数量超过上限或溢出 `u32`。
    CapacityExceeded {
        /// 允许的总量上限。
        capacity: u32,
        /// 操作前的货单总量。
        current: u32,
        /// 试图装入的数量。
        attempted: u32,
    },
    /// 卸载数量超过当前持有量。
    InsufficientItem {
        /// 物品键。
        item: String,
        /// 当前持有数量。
        available: u32,
        /// 请求卸载的数量。
        requested: u32,
    },
    /// 货单总量与无类型标量字段不一致。
    TotalMismatch {
        /// 期望的标量总量。
        expected: u32,
        /// 货单实际总量。
        actual: u32,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidItem { item } => write!(f, "无效的货单物品键: {item:?}"),
            Self::CapacityExceeded {
                capacity,
                current,
                attempted,
            } => write!(
                f,
                "货单超容：当前 {current} + 装入 {attempted} > 上限 {capacity}"
            ),
            Self::InsufficientItem {
                item,
                available,
                requested,
            } => write!(
                f,
                "货单余量不足：{item} 当前 {available}，请求卸载 {requested}"
            ),
            Self::TotalMismatch { expected, actual } => {
                write!(f, "货单总量与标量不一致：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl std::error::Error for ManifestError {}

/// 带物品键的多矿种货单，内部用 `BTreeMap` 保持确定性遍历顺序。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CargoManifest {
    items: BTreeMap<String, u32>,
}

fn validate_key(item: &str) -> Result<(), ManifestError> {
    if item.trim().is_empty() {
        return Err(ManifestError::InvalidItem {
            item: item.to_owned(),
        });
    }
    Ok(())
}

impl CargoManifest {
    /// 创建空货单。
    pub fn new() -> Self {
        Self::default()
    }

    /// 从键值对映射构建并校验货单；数量为 0 的条目会被忽略。
    pub fn from_entries(
        entries: BTreeMap<String, u32>,
        capacity: u32,
    ) -> Result<Self, ManifestError> {
        let mut manifest = Self::new();
        for (item, amount) in entries {
            manifest.load(&item, amount, capacity)?;
        }
        Ok(manifest)
    }

    /// 从旧版标量 `(item, amount)` 构造单矿种货单。
    pub fn from_scalar(item: &str, amount: u32, capacity: u32) -> Result<Self, ManifestError> {
        let mut manifest = Self::new();
        validate_key(item)?;
        manifest.load(item, amount, capacity)?;
        Ok(manifest)
    }

    /// 确定性有序的物品计数视图。
    pub fn items(&self) -> &BTreeMap<String, u32> {
        &self.items
    }

    /// 货单是否为空。
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// 查询某种物品的数量，未登记返回 0。
    pub fn get(&self, item: &str) -> u32 {
        self.items.get(item).copied().unwrap_or(0)
    }

    /// 精确计算总份数；若发生 `u32` 溢出则返回 `None`。
    pub fn checked_total(&self) -> Option<u32> {
        self.items
            .values()
            .try_fold(0u32, |acc, &v| acc.checked_add(v))
    }

    /// 总份数（饱和求和）。
    pub fn total(&self) -> u32 {
        self.items
            .values()
            .fold(0u32, |acc, &v| acc.saturating_add(v))
    }

    /// 校验当前货单是否未超过 `capacity`。
    pub fn check_capacity(&self, capacity: u32) -> Result<(), ManifestError> {
        let total = self
            .checked_total()
            .ok_or(ManifestError::CapacityExceeded {
                capacity,
                current: u32::MAX,
                attempted: 0,
            })?;
        if total > capacity {
            return Err(ManifestError::CapacityExceeded {
                capacity,
                current: total,
                attempted: 0,
            });
        }
        Ok(())
    }

    /// 与无类型标量总量（如 `Pod.cargo`、`Freight.hold`）核对。
    pub fn verify_total(&self, expected_scalar: u32) -> Result<(), ManifestError> {
        let actual = self.checked_total().ok_or(ManifestError::TotalMismatch {
            expected: expected_scalar,
            actual: u32::MAX,
        })?;
        if actual != expected_scalar {
            return Err(ManifestError::TotalMismatch {
                expected: expected_scalar,
                actual,
            });
        }
        Ok(())
    }

    /// 按矿种装入；若物品键无效或装入后超过 `capacity`，货单保持不变并返回错误。
    pub fn load(&mut self, item: &str, amount: u32, capacity: u32) -> Result<(), ManifestError> {
        validate_key(item)?;
        if amount == 0 {
            return Ok(());
        }
        let current = self.total();
        let next_total = self
            .checked_total()
            .and_then(|t| t.checked_add(amount))
            .ok_or(ManifestError::CapacityExceeded {
                capacity,
                current,
                attempted: amount,
            })?;
        if next_total > capacity {
            return Err(ManifestError::CapacityExceeded {
                capacity,
                current,
                attempted: amount,
            });
        }
        let next_item =
            self.get(item)
                .checked_add(amount)
                .ok_or(ManifestError::CapacityExceeded {
                    capacity,
                    current,
                    attempted: amount,
                })?;
        self.items.insert(item.to_owned(), next_item);
        Ok(())
    }

    /// 按矿种卸载；余量不足时货单保持不变并返回错误。归零的键会自动移除。
    pub fn unload(&mut self, item: &str, amount: u32) -> Result<u32, ManifestError> {
        validate_key(item)?;
        if amount == 0 {
            return Ok(0);
        }
        let available = self.get(item);
        if available < amount {
            return Err(ManifestError::InsufficientItem {
                item: item.to_owned(),
                available,
                requested: amount,
            });
        }
        let remain = available - amount;
        if remain == 0 {
            self.items.remove(item);
        } else {
            self.items.insert(item.to_owned(), remain);
        }
        Ok(amount)
    }

    /// 卸空指定物品并返回原有数量。
    pub fn unload_all(&mut self, item: &str) -> u32 {
        self.items.remove(item).unwrap_or(0)
    }

    /// 在两份货单之间原子转移指定数量的矿石，保证每份货只归属一处。
    pub fn transfer_to(
        &mut self,
        dest: &mut Self,
        item: &str,
        amount: u32,
        dest_capacity: u32,
    ) -> Result<u32, ManifestError> {
        let taken = self.unload(item, amount)?;
        if let Err(err) = dest.load(item, taken, dest_capacity) {
            // 装入失败时回滚源货单，避免货物凭空消失。
            let rollback_cap = self.total().saturating_add(taken);
            let _ = self.load(item, taken, rollback_cap);
            return Err(err);
        }
        Ok(taken)
    }

    /// 判断物品键是否属于已知外域矿种（兼容可选的 `base:` 前缀）。
    pub fn is_known_ore(item: &str) -> bool {
        let bare = item.strip_prefix("base:").unwrap_or(item);
        KNOWN_ORES.contains(&bare)
    }
}
