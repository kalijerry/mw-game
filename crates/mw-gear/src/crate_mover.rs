//! 箱机搬运车纯底座状态机：带内容物的储物箱/单块机器整件拾取与放下。
//!
//! 仅依赖游戏状态输入，不触及图形、墙钟、线程或文件系统；世界坐标统一使用 64 位 [`Coord`]。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use mw_coord::{dist_sq, Coord};
use serde::{Deserialize, Serialize};

/// 4 向水平朝向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs)]
pub enum Facing {
    North,
    East,
    South,
    West,
}

/// 可整件搬运的方块类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[allow(missing_docs)]
pub enum ContainerKind {
    StorageCrate,
    SingleMachine,
}

/// 容器或机器内的单个物品槽快照。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotEntry {
    /// 槽位下标。
    pub slot: u32,
    /// 物品标识。
    pub item_id: String,
    /// 物品数量。
    pub count: u64,
    /// 是否存放了一台已装载搬运车（用于禁止嵌套搬运）。
    pub contains_loaded_mover: bool,
}

/// 被搬运的容器或单块机器完整快照。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovedContainer {
    /// 方块类别。
    pub kind: ContainerKind,
    /// 方块标识。
    pub block_id: String,
    /// 放置时的 4 向朝向。
    pub facing: Facing,
    /// 可选的配方标识。
    pub recipe_id: Option<String>,
    /// 物品槽清单。
    pub slots: Vec<SlotEntry>,
    /// 扩展键值快照（有序映射以保证确定性）。
    pub extra: BTreeMap<String, String>,
}

impl MovedContainer {
    /// 计算所有槽位的物品总数；相加溢出时返回 `None`。
    pub fn total_items(&self) -> Option<u64> {
        self.slots
            .iter()
            .try_fold(0u64, |acc, entry| acc.checked_add(entry.count))
    }
    /// 检查容器内是否包含已装载的搬运车。
    pub fn has_loaded_mover(&self) -> bool {
        self.slots.iter().any(|entry| entry.contains_loaded_mover)
    }
    /// 按给定上限校验容器快照是否允许被搬运。
    pub fn validate(&self, limits: MoverLimits) -> Result<(), MoverError> {
        if self.block_id.trim().is_empty() {
            return Err(MoverError::EmptyBlockId);
        }
        let count = self.slots.len();
        let max = limits.max_slots;
        if count > max {
            return Err(MoverError::TooManySlots { count, max });
        }
        let (mut seen, mut total) = (BTreeSet::new(), 0u64);
        for e in &self.slots {
            if e.contains_loaded_mover {
                return Err(MoverError::NestedLoadedMover);
            }
            if !seen.insert(e.slot) {
                return Err(MoverError::DuplicateSlot { slot: e.slot });
            }
            if e.item_id.trim().is_empty() {
                return Err(MoverError::EmptyItemId { slot: e.slot });
            }
            total = total
                .checked_add(e.count)
                .ok_or(MoverError::ItemCountOverflow)?;
        }
        let max = limits.max_total_items;
        if total > max {
            return Err(MoverError::TooManyItems { total, max });
        }
        Ok(())
    }
}

/// 搬运车安全与消耗上限配置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct MoverLimits {
    pub max_slots: usize,
    pub max_total_items: u64,
    pub max_reach: u64,
    pub durability_per_op: u32,
    pub energy_per_op: u64,
}

impl Default for MoverLimits {
    fn default() -> Self {
        Self {
            max_slots: 128,
            max_total_items: 1_000_000,
            max_reach: 6,
            durability_per_op: 1,
            energy_per_op: 0,
        }
    }
}

/// 放下操作的目标格描述（64 位世界坐标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct TargetCell {
    pub pos: [Coord; 3],
    pub is_empty: bool,
    pub reachable: bool,
}

/// 搬运车操作失败原因。
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum MoverError {
    AlreadyLoaded,
    Empty,
    NestedLoadedMover,
    TargetOccupied,
    TargetUnreachable,
    InsufficientDurability { have: u32, need: u32 },
    InsufficientEnergy { have: u64, need: u64 },
    EmptyBlockId,
    EmptyItemId { slot: u32 },
    DuplicateSlot { slot: u32 },
    TooManySlots { count: usize, max: usize },
    ItemCountOverflow,
    TooManyItems { total: u64, max: u64 },
}

impl fmt::Display for MoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use MoverError as E;
        match self {
            E::AlreadyLoaded => f.write_str("搬运车已装载，不能重复拾取"),
            E::Empty => f.write_str("搬运车为空载，无法放下"),
            E::NestedLoadedMover => f.write_str("禁止嵌套拾取内含已装载搬运车的容器"),
            E::TargetOccupied => f.write_str("目标格非空"),
            E::TargetUnreachable => f.write_str("目标格不可达或超出范围"),
            E::InsufficientDurability { have, need } => write!(f, "耐久不足：{have}/{need}"),
            E::InsufficientEnergy { have, need } => write!(f, "电量不足：{have}/{need}"),
            E::EmptyBlockId => f.write_str("容器方块标识不能为空"),
            E::EmptyItemId { slot } => write!(f, "槽位 {slot} 物品标识不能为空"),
            E::DuplicateSlot { slot } => write!(f, "存在重复槽位下标 {slot}"),
            E::TooManySlots { count, max } => write!(f, "槽位数 {count} 超过上限 {max}"),
            E::ItemCountOverflow => f.write_str("容器物品总数发生溢出"),
            E::TooManyItems { total, max } => write!(f, "物品总数 {total} 超过上限 {max}"),
        }
    }
}

impl std::error::Error for MoverError {}

/// 箱机搬运车状态机。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrateMover {
    durability: u32,
    max_durability: u32,
    energy: u64,
    max_energy: u64,
    limits: MoverLimits,
    cargo: Option<MovedContainer>,
}

impl CrateMover {
    /// 创建一台空载搬运车。
    pub fn new(max_durability: u32, max_energy: u64, limits: MoverLimits) -> Self {
        Self {
            durability: max_durability,
            max_durability,
            energy: max_energy,
            max_energy,
            limits,
            cargo: None,
        }
    }
    /// 使用默认上限配置创建一台空载搬运车。
    pub fn with_defaults(max_durability: u32, max_energy: u64) -> Self {
        Self::new(max_durability, max_energy, MoverLimits::default())
    }
    /// 是否已装载容器或机器。
    pub fn is_loaded(&self) -> bool {
        self.cargo.is_some()
    }
    /// 只读查看当前装载的容器快照。
    pub fn cargo(&self) -> Option<&MovedContainer> {
        self.cargo.as_ref()
    }
    /// 当前剩余耐久。
    pub fn durability(&self) -> u32 {
        self.durability
    }
    /// 当前剩余电量。
    pub fn energy(&self) -> u64 {
        self.energy
    }
    /// 修理耐久，最多恢复到上限。
    pub fn repair(&mut self, amount: u32) {
        self.durability = self
            .durability
            .saturating_add(amount)
            .min(self.max_durability);
    }
    /// 补充电量，最多恢复到上限。
    pub fn recharge(&mut self, amount: u64) {
        self.energy = self.energy.saturating_add(amount).min(self.max_energy);
    }
    /// 拾取指定位置的容器或单块机器；任一校验失败时不修改搬运车状态。
    pub fn pickup(
        &mut self,
        actor_pos: [Coord; 3],
        source_pos: [Coord; 3],
        source_reachable: bool,
        container: MovedContainer,
    ) -> Result<(), MoverError> {
        if self.cargo.is_some() {
            return Err(MoverError::AlreadyLoaded);
        }
        if !source_reachable || !within_reach(actor_pos, source_pos, self.limits.max_reach) {
            return Err(MoverError::TargetUnreachable);
        }
        self.check_resources()?;
        container.validate(self.limits)?;
        self.durability -= self.limits.durability_per_op;
        self.energy -= self.limits.energy_per_op;
        self.cargo = Some(container);
        Ok(())
    }
    /// 将当前装载的容器放到目标格；可选覆盖朝向。任一校验失败时保留原状态。
    pub fn place(
        &mut self,
        actor_pos: [Coord; 3],
        target: TargetCell,
        facing_override: Option<Facing>,
    ) -> Result<MovedContainer, MoverError> {
        if self.cargo.is_none() {
            return Err(MoverError::Empty);
        }
        if !target.reachable || !within_reach(actor_pos, target.pos, self.limits.max_reach) {
            return Err(MoverError::TargetUnreachable);
        }
        if !target.is_empty {
            return Err(MoverError::TargetOccupied);
        }
        self.check_resources()?;
        self.durability -= self.limits.durability_per_op;
        self.energy -= self.limits.energy_per_op;
        let mut container = self.cargo.take().expect("checked loaded");
        if let Some(facing) = facing_override {
            container.facing = facing;
        }
        Ok(container)
    }
    fn check_resources(&self) -> Result<(), MoverError> {
        let (have, need) = (self.durability, self.limits.durability_per_op);
        if have < need {
            return Err(MoverError::InsufficientDurability { have, need });
        }
        let (have, need) = (self.energy, self.limits.energy_per_op);
        if have < need {
            return Err(MoverError::InsufficientEnergy { have, need });
        }
        Ok(())
    }
}

fn within_reach(origin: [Coord; 3], target: [Coord; 3], max_reach: u64) -> bool {
    let r = max_reach as u128;
    (dist_sq(origin, target) as u128) <= r.saturating_mul(r)
}
