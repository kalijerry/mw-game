//! 四幕主线阶段枚举、里程碑位掩码常量与幕数推算规则。

use serde::{Deserialize, Serialize};

/// 里程碑：已采集深层晶石。
pub const MS_DEEP_CRYSTAL_MINED: u32 = 1 << 0;
/// 里程碑：已合成深晶装备或工具。
pub const MS_CRYSTAL_GEAR_CRAFTED: u32 = 1 << 1;
/// 里程碑：已点燃炽隙传送门。
pub const MS_CINDER_PORTAL_LIT: u32 = 1 << 2;
/// 里程碑：已踏入炽隙维度。
pub const MS_ENTERED_CINDER_RIFT: u32 = 1 << 3;
/// 里程碑：已击败炽隙守卫。
pub const MS_RIFT_SENTINEL_DEFEATED: u32 = 1 << 4;
/// 里程碑：已使用定位器探测圣所。
pub const MS_SANCTUM_LOCATED: u32 = 1 << 5;
/// 里程碑：已点亮全部 4 座圣所门座。
pub const MS_ALL_PEDESTALS_LIT: u32 = 1 << 6;
/// 里程碑：已踏入终境虚空圣所。
pub const MS_ENTERED_VOID_SANCTUM: u32 = 1 << 7;
/// 里程碑：已摧毁全部 4 根护盾晶柱。
pub const MS_CRYSTALS_BROKEN: u32 = 1 << 8;
/// 里程碑：已击败界核守卫。
pub const MS_WARDEN_DEFEATED: u32 = 1 << 9;
/// 里程碑：已幂等发放圣所奖杯。
pub const MS_TROPHY_GRANTED: u32 = 1 << 10;
/// 里程碑：已踏入归途星门完成通关结算。
pub const MS_RETURNED_VICTORY: u32 = 1 << 11;

/// 全部合法里程碑位掩码。
pub const ALL_MILESTONES_MASK: u32 = (1u32 << 12) - 1;

/// 底座四幕主线阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum MainlineAct {
    /// 第一幕：深晶开采与装备。
    Act1CrystalGear = 1,
    /// 第二幕：建门进入炽隙并击败炽隙守卫。
    Act2CinderRift = 2,
    /// 第三幕：定位圣所并点亮 4 座门座。
    Act3SanctumGate = 3,
    /// 第四幕：进入终境圣所破盾斩首领并归途结算。
    Act4VoidSanctum = 4,
}

impl MainlineAct {
    /// 返回幕数序号（`1..=4`）。
    pub const fn number(self) -> u8 {
        self as u8
    }

    /// 返回面向界面的中文标题。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Act1CrystalGear => "第一幕 · 深晶武装",
            Self::Act2CinderRift => "第二幕 · 炽隙征途",
            Self::Act3SanctumGate => "第三幕 · 圣所启封",
            Self::Act4VoidSanctum => "第四幕 · 界核终战",
        }
    }
}

/// 根据里程碑位掩码与通关状态推算当前所在主线幕数。
pub const fn current_act(milestones_mask: u32, victory: bool) -> MainlineAct {
    let act4_bits = MS_ALL_PEDESTALS_LIT
        | MS_ENTERED_VOID_SANCTUM
        | MS_CRYSTALS_BROKEN
        | MS_WARDEN_DEFEATED
        | MS_TROPHY_GRANTED
        | MS_RETURNED_VICTORY;
    let act3_bits = MS_RIFT_SENTINEL_DEFEATED | MS_SANCTUM_LOCATED;
    let act2_bits = MS_CRYSTAL_GEAR_CRAFTED | MS_CINDER_PORTAL_LIT | MS_ENTERED_CINDER_RIFT;
    if victory || (milestones_mask & act4_bits) != 0 {
        MainlineAct::Act4VoidSanctum
    } else if (milestones_mask & act3_bits) != 0 {
        MainlineAct::Act3SanctumGate
    } else if (milestones_mask & act2_bits) != 0 {
        MainlineAct::Act2CinderRift
    } else {
        MainlineAct::Act1CrystalGear
    }
}
