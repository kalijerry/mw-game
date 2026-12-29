//! 纯底座展示与陈列件规则：物品展示框、盔甲架、花盆与饰纹陶罐。
//!
//! 仅含与渲染、网络解耦的确定性状态机与比较器信号映射；法向使用 64 位 [`mw_world::Coord`]。

mod frame;
mod pot;
mod stand;

pub use frame::{DisplayFrame, FrameFacing, FrameKind, FRAME_ROTATION_STEPS};
pub use pot::{
    is_pottable, DecoratedPot, FlowerPot, PotDrop, PotFace, DEFAULT_POT_CAPACITY,
    MAX_DISPLAY_SIGNAL, PLAIN_POT_BRICK_KEY, POTTABLE_ITEMS, POT_FACE_COUNT,
};
pub use stand::{can_equip_in_slot, ArmorStand, StandPose, StandSlot, STAND_POSE_COUNT};

/// 展示与陈列件规则错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisplayError {
    /// 花盆已栽植植物。
    PotOccupied,
    /// 物品不在花盆合法栽植表内。
    NotPottable(String),
    /// 物品与盔甲架槽位不匹配。
    InvalidStandEquip {
        /// 目标槽位。
        slot: StandSlot,
        /// 物品键名。
        item_key: String,
    },
    /// 陶罐容量必须大于 0。
    InvalidPotCapacity(u16),
    /// 陶罐单组储物已有不同物品，禁止混放。
    PotItemMismatch {
        /// 罐内已有物品键名。
        existing: String,
        /// 尝试放入的物品键名。
        attempted: String,
    },
}
