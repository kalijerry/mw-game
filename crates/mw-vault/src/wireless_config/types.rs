//! 无线中继档位、介质、角色、频道与单档规格定义。

use crate::federation::NetId;

/// 无线中继锚点的档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum RelayTier {
    /// 标准档：仅限同维度中继。
    Standard = 0,
    /// 增强档：支持跨维度中继，较高带宽与中等损耗。
    Enhanced = 1,
    /// 高维档：支持跨维度中继，高带宽与低损耗。
    Dimensional = 2,
}

impl RelayTier {
    /// 由字节编码还原档位。
    pub fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(Self::Standard),
            1 => Some(Self::Enhanced),
            2 => Some(Self::Dimensional),
            _ => None,
        }
    }

    /// 由命令行名称解析档位。
    pub fn parse_name(s: &str) -> Option<Self> {
        match s {
            "standard" => Some(Self::Standard),
            "enhanced" => Some(Self::Enhanced),
            "dimensional" => Some(Self::Dimensional),
            _ => None,
        }
    }

    /// 规范名称。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Enhanced => "enhanced",
            Self::Dimensional => "dimensional",
        }
    }
}

/// 无线中继传递的单一介质类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum RelayMedium {
    /// 电力。
    Power = 0,
    /// 物品。
    Item = 1,
    /// 流体。
    Fluid = 2,
}

impl RelayMedium {
    /// 由字节编码还原介质。
    pub fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(Self::Power),
            1 => Some(Self::Item),
            2 => Some(Self::Fluid),
            _ => None,
        }
    }

    /// 由命令行名称解析介质。
    pub fn parse_name(s: &str) -> Option<Self> {
        match s {
            "power" => Some(Self::Power),
            "item" => Some(Self::Item),
            "fluid" => Some(Self::Fluid),
            _ => None,
        }
    }
}

/// 无线中继锚点角色：发射端或接收端。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum RelayRole {
    /// 发射端。
    Transmitter = 0,
    /// 接收端。
    Receiver = 1,
}

impl RelayRole {
    /// 由字节编码还原角色。
    pub fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(Self::Transmitter),
            1 => Some(Self::Receiver),
            _ => None,
        }
    }

    /// 由命令行名称解析角色。
    pub fn parse_name(s: &str) -> Option<Self> {
        match s {
            "tx" | "transmitter" => Some(Self::Transmitter),
            "rx" | "receiver" => Some(Self::Receiver),
            _ => None,
        }
    }
}

/// 无线中继配对频道：按所属网络与频道号双键隔离，避免不同网络或频道串流。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RelayChannel {
    /// 所属库网编号。
    pub net: NetId,
    /// 网络内频道编号。
    pub id: u32,
}

/// 单档无线中继的权威带宽、能耗与跨维损耗规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayTierSpec {
    /// 是否允许跨维度中继。
    pub allow_cross_dim: bool,
    /// 物品介质单窗口最大吞吐量（件）。
    pub items_per_window: u64,
    /// 流体介质单窗口最大吞吐量（毫升）。
    pub fluid_ml_per_window: u64,
    /// 电力介质单窗口最大吞吐量。
    pub power_per_window: u64,
    /// 每个活跃窗口首次通信时收取的待机能耗。
    pub standby_energy: u64,
    /// 每转移一件物品的能耗。
    pub item_energy_cost: u64,
    /// 每转移一升流体的能耗（按毫升向上取整）。
    pub fluid_energy_per_l: u64,
    /// 跨维度中继损耗万分比。
    pub cross_dim_loss_bps: u32,
}

impl RelayTierSpec {
    /// 指定介质在单个 1,000 毫秒窗口内的最大吞吐量。
    pub fn bandwidth(self, medium: RelayMedium) -> u64 {
        match medium {
            RelayMedium::Power => self.power_per_window,
            RelayMedium::Item => self.items_per_window,
            RelayMedium::Fluid => self.fluid_ml_per_window,
        }
    }

    /// 计算转移 `amount` 单位指定介质的能耗（流体按每升向上取整）。
    pub fn transfer_energy(self, medium: RelayMedium, amount: u64) -> u64 {
        match medium {
            RelayMedium::Power => 0,
            RelayMedium::Item => self.item_energy_cost.saturating_mul(amount),
            RelayMedium::Fluid => {
                let numer = u128::from(amount).saturating_mul(u128::from(self.fluid_energy_per_l));
                numer.div_ceil(1_000).min(u128::from(u64::MAX)) as u64
            }
        }
    }
}
