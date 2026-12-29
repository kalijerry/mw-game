//! 跨维度无线输电与物料/流体中继：按 `(网络, 频道, 介质)` 配对发射与接收锚点。
//!
//! 统一按 1,000 毫秒游戏时间窗口限制带宽，每窗口首次通信收取待机能耗，
//! 物料与流体另按传输量扣费并严格守恒；跨维度传输要求双方档位允许且远端区块已常驻。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::ChunkPos;

mod codec;

use crate::access::PlayerId;
use crate::tunnel::WINDOW_MS;
use crate::wireless::{Area, BPS_SCALE};
use crate::wireless_config::{
    cell_chunk, ChunkResidency, RelayChannel, RelayMedium, RelayRole, RelayTier, WirelessRules,
};
use crate::Cell;

/// 单个无线中继锚点（发射端或接收端）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelayAnchor {
    pub id: u32,
    pub channel: RelayChannel,
    pub medium: RelayMedium,
    pub role: RelayRole,
    pub tier: RelayTier,
    pub area: Area,
    pub at: Cell,
    pub online: bool,
    /// 本地权威能量缓冲，用于支付每窗口待机能耗与物料/流体传输能耗。
    pub energy_buffer: u64,
    /// 允许操作该锚点的玩家集合；调用方须在集合内方可发起中继传输。
    pub authorized: BTreeSet<PlayerId>,
}

/// 无线中继校验或执行失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelayError {
    DuplicateAnchor(u32),
    UnknownAnchor(u32),
    ChannelMismatch,
    SameRole,
    Unauthorized,
    Offline,
    CrossDimLocked,
    AnchorUnloaded { area: Area, chunk: ChunkPos },
    FullLoss,
    NoPower { need: u64, have: u64 },
    BandwidthExhausted { available: u64 },
    ZeroAmount,
}

/// 单次无线中继结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelayTransfer {
    pub sent: u64,
    pub received: u64,
    pub loss: u64,
    pub energy_spent: u64,
    pub loss_bps: u32,
    pub window: u64,
}

/// 无线中继锚点与游戏时间窗口额度登记表（全程 `BTreeMap`，结果完全确定）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RelayRegistry {
    anchors: BTreeMap<u32, RelayAnchor>,
    /// `(net, channel_id, medium)` -> `(window, used_amount)`。
    quota: BTreeMap<(u32, u32, u8), (u64, u64)>,
    /// 锚点编号 -> 已结算待机能耗的最新窗口序号。
    standby_paid: BTreeMap<u32, u64>,
}

impl RelayRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_anchor(&mut self, anchor: RelayAnchor) -> Result<(), RelayError> {
        if self.anchors.contains_key(&anchor.id) {
            return Err(RelayError::DuplicateAnchor(anchor.id));
        }
        self.anchors.insert(anchor.id, anchor);
        Ok(())
    }

    pub fn remove_anchor(&mut self, id: u32) -> Option<RelayAnchor> {
        self.standby_paid.remove(&id);
        self.anchors.remove(&id)
    }

    pub fn anchor(&self, id: u32) -> Option<&RelayAnchor> {
        self.anchors.get(&id)
    }

    pub fn authorize(&mut self, id: u32, actor: PlayerId) -> Result<(), RelayError> {
        let a = self
            .anchors
            .get_mut(&id)
            .ok_or(RelayError::UnknownAnchor(id))?;
        a.authorized.insert(actor);
        Ok(())
    }

    pub fn set_online(&mut self, id: u32, online: bool) -> Result<(), RelayError> {
        let a = self
            .anchors
            .get_mut(&id)
            .ok_or(RelayError::UnknownAnchor(id))?;
        a.online = online;
        Ok(())
    }

    /// 给指定锚点的能量缓冲充电（饱和相加）。
    pub fn charge_anchor(&mut self, id: u32, amount: u64) -> Result<u64, RelayError> {
        let a = self
            .anchors
            .get_mut(&id)
            .ok_or(RelayError::UnknownAnchor(id))?;
        a.energy_buffer = a.energy_buffer.saturating_add(amount);
        Ok(a.energy_buffer)
    }

    /// 列出同一 `(网络, 频道, 介质)` 下处于在线状态的锚点编号（升序）。
    pub fn channel_members(&self, channel: RelayChannel, medium: RelayMedium) -> Vec<u32> {
        self.anchors
            .values()
            .filter(|a| a.online && a.channel == channel && a.medium == medium)
            .map(|a| a.id)
            .collect()
    }

    /// 剩余带宽额度（当前 1,000 毫秒窗口）。
    pub fn remaining_bandwidth(
        &self,
        tx_id: u32,
        rx_id: u32,
        now_ms: u64,
        rules: WirelessRules,
    ) -> Result<u64, RelayError> {
        let (tx, rx) = self.pair_checked(tx_id, rx_id)?;
        let cap = rules
            .relay(tx.tier)
            .bandwidth(tx.medium)
            .min(rules.relay(rx.tier).bandwidth(rx.medium));
        let key = (tx.channel.net, tx.channel.id, tx.medium as u8);
        let window = now_ms / WINDOW_MS;
        let used = match self.quota.get(&key) {
            Some(&(w, n)) if w == window => n,
            _ => 0,
        };
        Ok(cap.saturating_sub(used))
    }

    fn pair_checked(
        &self,
        tx_id: u32,
        rx_id: u32,
    ) -> Result<(&RelayAnchor, &RelayAnchor), RelayError> {
        let tx = self
            .anchors
            .get(&tx_id)
            .ok_or(RelayError::UnknownAnchor(tx_id))?;
        let rx = self
            .anchors
            .get(&rx_id)
            .ok_or(RelayError::UnknownAnchor(rx_id))?;
        if tx.channel != rx.channel || tx.medium != rx.medium {
            return Err(RelayError::ChannelMismatch);
        }
        if tx.role != RelayRole::Transmitter || rx.role != RelayRole::Receiver {
            return Err(RelayError::SameRole);
        }
        Ok((tx, rx))
    }

    /// 按权威频道、授权、常驻区块、窗口带宽与能耗原子结算一次中继传输。
    /// 任一校验失败时不修改能量缓冲、待机标记或窗口额度。
    #[allow(clippy::too_many_arguments)]
    pub fn transfer(
        &mut self,
        tx_id: u32,
        rx_id: u32,
        actor: PlayerId,
        amount: u64,
        now_ms: u64,
        residency: &dyn ChunkResidency,
        rules: WirelessRules,
    ) -> Result<RelayTransfer, RelayError> {
        if amount == 0 {
            return Err(RelayError::ZeroAmount);
        }
        let (tx, rx) = self.pair_checked(tx_id, rx_id)?;
        if !tx.online || !rx.online {
            return Err(RelayError::Offline);
        }
        if !tx.authorized.contains(&actor) || !rx.authorized.contains(&actor) {
            return Err(RelayError::Unauthorized);
        }
        let tx_spec = rules.relay(tx.tier);
        let rx_spec = rules.relay(rx.tier);
        let cross_dim = tx.area != rx.area;
        if cross_dim {
            if !tx_spec.allow_cross_dim || !rx_spec.allow_cross_dim {
                return Err(RelayError::CrossDimLocked);
            }
            for a in [tx, rx] {
                let chunk = cell_chunk(a.at);
                if !residency.is_loaded(a.area, chunk) {
                    return Err(RelayError::AnchorUnloaded {
                        area: a.area,
                        chunk,
                    });
                }
            }
        }
        let loss_bps = if cross_dim {
            tx_spec.cross_dim_loss_bps.max(rx_spec.cross_dim_loss_bps)
        } else {
            0
        };
        if loss_bps >= BPS_SCALE {
            return Err(RelayError::FullLoss);
        }
        let window = now_ms / WINDOW_MS;
        let cap = tx_spec
            .bandwidth(tx.medium)
            .min(rx_spec.bandwidth(rx.medium));
        let qk = (tx.channel.net, tx.channel.id, tx.medium as u8);
        let used = match self.quota.get(&qk) {
            Some(&(w, n)) if w == window => n,
            _ => 0,
        };
        let available = cap.saturating_sub(used);
        if available == 0 {
            return Err(RelayError::BandwidthExhausted { available: 0 });
        }
        let sent = amount.min(available);
        let tx_standby = if self.standby_paid.get(&tx_id) == Some(&window) {
            0
        } else {
            tx_spec.standby_energy
        };
        let rx_standby = if self.standby_paid.get(&rx_id) == Some(&window) {
            0
        } else {
            rx_spec.standby_energy
        };
        let move_energy = tx_spec
            .transfer_energy(tx.medium, sent)
            .max(rx_spec.transfer_energy(rx.medium, sent));
        let tx_need = tx_standby.saturating_add(move_energy);
        if tx.energy_buffer < tx_need {
            return Err(RelayError::NoPower {
                need: tx_need,
                have: tx.energy_buffer,
            });
        }
        if rx.energy_buffer < rx_standby {
            return Err(RelayError::NoPower {
                need: rx_standby,
                have: rx.energy_buffer,
            });
        }
        let received = if tx.medium == RelayMedium::Power {
            let keep = u128::from(BPS_SCALE.saturating_sub(loss_bps));
            ((u128::from(sent) * keep) / u128::from(BPS_SCALE)) as u64
        } else {
            sent
        };
        let loss = sent - received;
        self.anchors.get_mut(&tx_id).unwrap().energy_buffer -= tx_need;
        self.anchors.get_mut(&rx_id).unwrap().energy_buffer -= rx_standby;
        self.standby_paid.insert(tx_id, window);
        self.standby_paid.insert(rx_id, window);
        self.quota.insert(qk, (window, used.saturating_add(sent)));
        Ok(RelayTransfer {
            sent,
            received,
            loss,
            energy_spent: tx_need.saturating_add(rx_standby),
            loss_bps,
            window,
        })
    }
}
