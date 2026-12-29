//! 无线终端分档与跨维度无线中继的公共配置、频道标识及区块常驻协作接口。
//!
//! 数值默认读自 `data/vault_wireless.json`，全部为整数且只依赖游戏时间窗口。
//! 远端区块常驻检查复用 `mw_world::load_tickets::LoadTickets`，不重复实现底层加载器。

use std::collections::BTreeMap;
use std::sync::OnceLock;

use mw_world::load_tickets::LoadTickets;
use mw_world::{BlockPos, ChunkPos};

mod parse;

use crate::federation::NetId;
use crate::wireless::Area;
use crate::Cell;

/// 便携无线终端的解锁档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum TerminalTier {
    /// 初期档：绑定主库网后，仅限同维度基础半径（默认 16 格）内远程存取与下单。
    Local = 0,
    /// 基地档：同维度内随接入点增程件扩大（最高 48 格），仍不允许跨维度。
    Base = 1,
    /// 跨维档：支持跨维度实时访问与下单；跨维时要求核心所在区块已常驻加载。
    CrossDim = 2,
}

impl TerminalTier {
    /// 由字节编码还原档位。
    pub fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(Self::Local),
            1 => Some(Self::Base),
            2 => Some(Self::CrossDim),
            _ => None,
        }
    }

    /// 由命令行名称解析档位。
    pub fn parse_name(s: &str) -> Option<Self> {
        match s {
            "local" => Some(Self::Local),
            "base" => Some(Self::Base),
            "cross_dim" => Some(Self::CrossDim),
            _ => None,
        }
    }

    /// 规范名称。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Base => "base",
            Self::CrossDim => "cross_dim",
        }
    }
}

/// 单档便携无线终端的数值规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalTierSpec {
    pub allow_cross_dim: bool,
    pub max_radius: i64,
    pub op_cost: u32,
    /// 无专属跨维中继覆盖时，直连主库网核心采用的附加能耗万分比。
    pub cross_dim_loss_bps: u32,
}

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
    Power = 0,
    Item = 1,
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
    Transmitter = 0,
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
    pub net: NetId,
    pub id: u32,
}

/// 单档无线中继的权威带宽、能耗与跨维损耗规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayTierSpec {
    pub allow_cross_dim: bool,
    pub items_per_window: u64,
    pub fluid_ml_per_window: u64,
    pub power_per_window: u64,
    pub standby_energy: u64,
    pub item_energy_cost: u64,
    pub fluid_energy_per_l: u64,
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

/// 从 `data/vault_wireless.json` 读取的无线系统总规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WirelessRules {
    pub terminal_battery_full: u32,
    pub terminal_open_cost: u32,
    pub local: TerminalTierSpec,
    pub base: TerminalTierSpec,
    pub cross_dim: TerminalTierSpec,
    pub standard: RelayTierSpec,
    pub enhanced: RelayTierSpec,
    pub dimensional: RelayTierSpec,
}

impl Default for WirelessRules {
    fn default() -> Self {
        static RULES: OnceLock<WirelessRules> = OnceLock::new();
        *RULES.get_or_init(|| {
            Self::parse(include_str!("../data/vault_wireless.json")).expect("内置无线配置合法")
        })
    }
}

impl WirelessRules {
    /// 查询便携终端某档位的规则。
    pub fn terminal(self, tier: TerminalTier) -> TerminalTierSpec {
        match tier {
            TerminalTier::Local => self.local,
            TerminalTier::Base => self.base,
            TerminalTier::CrossDim => self.cross_dim,
        }
    }

    /// 查询无线中继某档位的规则。
    pub fn relay(self, tier: RelayTier) -> RelayTierSpec {
        match tier {
            RelayTier::Standard => self.standard,
            RelayTier::Enhanced => self.enhanced,
            RelayTier::Dimensional => self.dimensional,
        }
    }
}

/// 将 64 位方块格坐标转换为所属 16³ 区块坐标（负数向下取整）。
pub fn cell_chunk(cell: Cell) -> ChunkPos {
    BlockPos::new(cell[0], cell[1], cell[2]).chunk()
}

/// 只读区块常驻查询接口，供跨维度无线终端与中继复用现有 `LoadTickets`。
pub trait ChunkResidency {
    /// 指定区域内的区块是否处于强制加载或常驻状态。
    fn is_loaded(&self, area: Area, chunk: ChunkPos) -> bool;
}

impl ChunkResidency for BTreeMap<Area, LoadTickets> {
    fn is_loaded(&self, area: Area, chunk: ChunkPos) -> bool {
        self.get(&area).is_some_and(|t| t.is_forced(chunk))
    }
}

impl ChunkResidency for (Area, &LoadTickets) {
    fn is_loaded(&self, area: Area, chunk: ChunkPos) -> bool {
        self.0 == area && self.1.is_forced(chunk)
    }
}
