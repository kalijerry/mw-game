//! 盔甲架规则：4 槽护甲/头颅/滑翔翼、双持物品与姿态/信号改姿。

use super::DisplayError;

/// 盔甲架信号改姿支持的姿态数量。
pub const STAND_POSE_COUNT: usize = 8;

/// 盔甲架槽位：4 个护甲/头颅/滑翔翼槽与 2 个手持槽。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StandSlot {
    /// 头部（头盔/头颅/雕纹瓜）。
    Head,
    /// 胸部（胸甲/滑翔翼）。
    Chest,
    /// 腿部（护腿）。
    Legs,
    /// 脚部（靴子）。
    Feet,
    /// 主手。
    MainHand,
    /// 副手。
    OffHand,
}

impl StandSlot {
    const fn index(self) -> usize {
        self as usize
    }
}

/// 盔甲架姿态（支持信号改姿）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StandPose {
    /// 默认。
    Default,
    /// 立正。
    Standing,
    /// 敬礼。
    Salute,
    /// 警戒。
    Alert,
    /// 行进。
    March,
    /// 挥手。
    Wave,
    /// 防御。
    Guard,
    /// 致意。
    Bow,
}

impl StandPose {
    /// 按信号序号排列的全部姿态。
    pub const ALL: [Self; STAND_POSE_COUNT] = [
        Self::Default,
        Self::Standing,
        Self::Salute,
        Self::Alert,
        Self::March,
        Self::Wave,
        Self::Guard,
        Self::Bow,
    ];

    /// 信号强度映射至姿态（超上限时钳制在末态）。
    pub const fn from_signal(strength: u8) -> Self {
        let idx = strength as usize;
        Self::ALL[if idx >= STAND_POSE_COUNT {
            STAND_POSE_COUNT - 1
        } else {
            idx
        }]
    }
}

/// 校验物品是否允许穿戴或手持于盔甲架指定槽位。
pub fn can_equip_in_slot(slot: StandSlot, item_key: &str) -> bool {
    if item_key.is_empty() {
        return false;
    }
    match slot {
        StandSlot::Head => {
            matches!(item_key, "carved_gourd" | "gourd_lantern")
                || ["_helmet", "_cap", "_head", "_skull", "_mask"]
                    .iter()
                    .any(|s| item_key.ends_with(s))
        }
        StandSlot::Chest => {
            matches!(item_key, "glider" | "wing_glider" | "wind_glider")
                || ["_chestplate", "_tunic", "_glider"]
                    .iter()
                    .any(|s| item_key.ends_with(s))
        }
        StandSlot::Legs => ["_leggings", "_greaves"]
            .iter()
            .any(|s| item_key.ends_with(s)),
        StandSlot::Feet => ["_boots", "_shoes"].iter().any(|s| item_key.ends_with(s)),
        StandSlot::MainHand | StandSlot::OffHand => true,
    }
}

/// 盔甲架：4 槽护甲/头颅/滑翔翼、双持与信号改姿。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmorStand {
    slots: [Option<String>; 6],
    pose: StandPose,
    /// 是否显示双臂。
    pub show_arms: bool,
    /// 是否带底部石座。
    pub has_base_plate: bool,
}

impl Default for ArmorStand {
    fn default() -> Self {
        Self {
            slots: Default::default(),
            pose: StandPose::Default,
            show_arms: false,
            has_base_plate: true,
        }
    }
}

impl ArmorStand {
    /// 创建空盔甲架。
    pub fn new() -> Self {
        Self::default()
    }
    /// 读取指定槽位物品。
    pub fn slot(&self, slot: StandSlot) -> Option<&str> {
        self.slots[slot.index()].as_deref()
    }
    /// 当前姿态。
    pub fn pose(&self) -> StandPose {
        self.pose
    }
    /// 穿戴或卸下指定槽位物品并返回旧物；护甲/头颅/滑翔翼槽校验匹配性。
    pub fn equip(
        &mut self,
        slot: StandSlot,
        item: Option<String>,
    ) -> Result<Option<String>, DisplayError> {
        if let Some(ref key) = item {
            if !can_equip_in_slot(slot, key) {
                return Err(DisplayError::InvalidStandEquip {
                    slot,
                    item_key: key.clone(),
                });
            }
        }
        Ok(std::mem::replace(&mut self.slots[slot.index()], item))
    }
    /// 循环切换至下一姿态。
    pub fn cycle_pose(&mut self) -> StandPose {
        self.pose = StandPose::ALL[(self.pose as usize + 1) % STAND_POSE_COUNT];
        self.pose
    }
    /// 按信号强度直接改姿。
    pub fn apply_signal_pose(&mut self, strength: u8) -> StandPose {
        self.pose = StandPose::from_signal(strength);
        self.pose
    }
    /// 按固定槽位顺序收集所有非空装备（供拆除掉落）。
    pub fn equipped_items(&self) -> Vec<String> {
        self.slots.iter().filter_map(Clone::clone).collect()
    }
}
