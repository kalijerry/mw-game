//! 生存确定性区块加载扩展：维度门限时加载票。
//!
//! - 全部计时严格使用整数游戏毫秒（`now_ms`），不读取墙钟；
//! - 不依赖任何可选玩法包，纯底座即可直接启用；
//! - 同中心同半径重复穿过时原地续期，超出子配额或总预算时原子拒绝扩张。

use super::TicketHost;
use anyhow::{ensure, Result};
use mw_world::{ChunkPos, LoadTicket, TicketSource, MAX_TICKET_RADIUS};
use std::collections::BTreeSet;

/// 维度门临时加载票的系统所有者编号（非 `0`，同时受单所有者上限约束）。
pub(in crate::authority) const PORTAL_TICKET_OWNER: u64 = u64::MAX - 100;
/// 维度门临时加载票默认存活时长（游戏毫秒）：15 秒。
pub(in crate::authority) const DEFAULT_PORTAL_TICKET_TTL_MS: u64 = 15_000;
/// 维度门临时加载票默认水平半径（区块）：`1` 表示 `3×3`。
pub(in crate::authority) const DEFAULT_PORTAL_TICKET_RADIUS_H: u8 = 1;
/// 维度门临时加载票默认垂直半径（区块）：`1` 表示 `3` 层。
pub(in crate::authority) const DEFAULT_PORTAL_TICKET_RADIUS_V: u8 = 1;
/// 单维度内维度门临时票据允许占用的去重区块子上限（防刷门耗尽世界配额）。
pub(in crate::authority) const DEFAULT_PORTAL_MAX_CHUNKS: usize = 36;

/// 维度门临时加载票配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) struct PortalTicketConfig {
    /// 票据存活时长（游戏毫秒）；`0` 表示关闭。
    pub(in crate::authority) ttl_ms: u64,
    /// 水平加载半径（区块）。
    pub(in crate::authority) radius_h: u8,
    /// 垂直加载半径（区块）。
    pub(in crate::authority) radius_v: u8,
    /// 单维度门流量可占用的最大去重区块数。
    pub(in crate::authority) max_world_chunks: usize,
}

impl Default for PortalTicketConfig {
    fn default() -> Self {
        Self {
            ttl_ms: DEFAULT_PORTAL_TICKET_TTL_MS,
            radius_h: DEFAULT_PORTAL_TICKET_RADIUS_H,
            radius_v: DEFAULT_PORTAL_TICKET_RADIUS_V,
            max_world_chunks: DEFAULT_PORTAL_MAX_CHUNKS,
        }
    }
}

impl PortalTicketConfig {
    /// 是否启用了维度门限时加载票。
    pub(in crate::authority) fn enabled(self) -> bool {
        self.ttl_ms > 0
            && self.max_world_chunks > 0
            && self.radius_h <= MAX_TICKET_RADIUS
            && self.radius_v <= MAX_TICKET_RADIUS
    }
}

impl TicketHost {
    /// 为穿过维度门的实体或掉落物授予目标侧限时加载票。
    ///
    /// - 同中心同半径已有有效门票时直接续期，不重复占槽；
    /// - 若新增会超过 `cfg.max_world_chunks` 或世界/所有者总预算，返回 `Ok(None)` 拒绝扩张。
    pub(in crate::authority) fn grant_portal_ticket(
        &mut self,
        center: ChunkPos,
        now_ms: u64,
        cfg: PortalTicketConfig,
    ) -> Result<Option<LoadTicket>> {
        if !cfg.enabled() {
            return Ok(None);
        }
        ensure!(
            cfg.radius_h <= MAX_TICKET_RADIUS && cfg.radius_v <= MAX_TICKET_RADIUS,
            "portal ticket radius out of range"
        );
        let _ = self.expire(now_ms);
        let expires = now_ms.saturating_add(cfg.ttl_ms);
        if let Some(existing) = self.tickets_ref().list().into_iter().find(|t| {
            t.source == TicketSource::Internal
                && t.owner == PORTAL_TICKET_OWNER
                && t.center == center
                && t.radius_h == cfg.radius_h
                && t.radius_v == cfg.radius_v
        }) {
            let next_exp = existing
                .expires_at_ms
                .map_or(expires, |old| old.max(expires));
            return Ok(Some(self.renew(existing.id, Some(next_exp))?));
        }
        let candidate = LoadTicket {
            id: 0,
            source: TicketSource::Internal,
            owner: PORTAL_TICKET_OWNER,
            center,
            radius_h: cfg.radius_h,
            radius_v: cfg.radius_v,
            expires_at_ms: Some(expires),
        };
        let mut portal_chunks = BTreeSet::new();
        for t in self
            .tickets_ref()
            .list()
            .into_iter()
            .filter(|t| t.owner == PORTAL_TICKET_OWNER)
        {
            if let Ok(list) = t.try_chunks() {
                portal_chunks.extend(list);
            }
        }
        portal_chunks.extend(candidate.try_chunks()?);
        if portal_chunks.len() > cfg.max_world_chunks {
            return Ok(None);
        }
        match self.add(
            TicketSource::Internal,
            PORTAL_TICKET_OWNER,
            center,
            cfg.radius_h,
            cfg.radius_v,
            Some(expires),
            now_ms,
        ) {
            Ok(ticket) => Ok(Some(ticket)),
            Err(_) => Ok(None),
        }
    }
}
