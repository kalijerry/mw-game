//! 同服玩家造型分享的权威状态、单调加入代号与可见集合快照。
//!
//! 仅保存稳定标识与单调序号；不加载模型、贴图或图形设备，也不写入存档或重放日志。
use super::{hash_ticket, AuthorityState, PlayerId, VisiblePlayer};
use mw_wire::{OutfitRef, WardrobeChoice, WardrobeEvent, WardrobeSnapshot, WARDROBE_VERSION};
use std::collections::BTreeMap;

/// 补发间隔（毫秒），防止单帧丢包后状态长期不一致。
const REPEAT_MS: u64 = 2000;

/// 服务端对上行造型选择的回执。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WardrobeReply {
    /// 选择已接受（或与当前值相同，幂等返回当前代号与序号）。
    Accepted {
        /// 本次加入分配的单调不复用代号。
        join: u64,
        /// 本次加入内的造型修订序号。
        seq: u64,
    },
    /// 服务端关闭了造型分享能力，或该玩家代号/序号已耗尽。
    Disabled,
    /// 请求非法、未入场或凭据已过期，未改变任何玩家状态。
    Rejected,
}

impl WardrobeReply {
    /// 编码为紧凑小端字节序列。
    pub fn encode(self) -> Vec<u8> {
        match self {
            Self::Accepted { join, seq } => {
                let mut out = Vec::with_capacity(17);
                out.push(0);
                out.extend_from_slice(&join.to_le_bytes());
                out.extend_from_slice(&seq.to_le_bytes());
                out
            }
            Self::Disabled => vec![1],
            Self::Rejected => vec![2],
        }
    }

    /// 解码服务端回执，拒绝未知标记与尾随字节。
    pub fn decode(raw: &[u8]) -> anyhow::Result<Self> {
        match raw.first().copied() {
            Some(0) if raw.len() == 17 => Ok(Self::Accepted {
                join: u64::from_le_bytes(raw[1..9].try_into()?),
                seq: u64::from_le_bytes(raw[9..17].try_into()?),
            }),
            Some(1) if raw.len() == 1 => Ok(Self::Disabled),
            Some(2) if raw.len() == 1 => Ok(Self::Rejected),
            _ => anyhow::bail!("invalid wardrobe reply"),
        }
    }
}

struct ActiveLook {
    join: u64,
    seq: u64,
    look: Option<OutfitRef>,
    exhausted: bool,
}

/// 跨维度共享的造型状态表（从不落盘，重连必分配更大 `join` 且不回绕）。
pub(in crate::authority) struct WardrobeHost {
    enabled: bool,
    last_join: BTreeMap<PlayerId, u64>,
    active: BTreeMap<PlayerId, ActiveLook>,
    rejected: BTreeMap<&'static str, u64>,
}

impl Default for WardrobeHost {
    fn default() -> Self {
        Self {
            enabled: true,
            last_join: BTreeMap::new(),
            active: BTreeMap::new(),
            rejected: BTreeMap::new(),
        }
    }
}

impl WardrobeHost {
    pub(in crate::authority) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.active.clear();
        }
    }

    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }

    pub(super) fn on_join(&mut self, id: PlayerId) {
        if !self.enabled {
            self.active.remove(&id);
            return;
        }
        let next = match self.last_join.get(&id).copied() {
            None => 1,
            Some(prev) => match prev.checked_add(1) {
                Some(n) => n,
                None => {
                    self.active.remove(&id);
                    self.note_reject("join_exhausted");
                    return;
                }
            },
        };
        self.last_join.insert(id, next);
        self.active.insert(
            id,
            ActiveLook {
                join: next,
                seq: 0,
                look: None,
                exhausted: false,
            },
        );
    }

    pub(super) fn on_leave(&mut self, id: PlayerId) {
        self.active.remove(&id);
    }

    fn note_reject(&mut self, reason: &'static str) {
        *self.rejected.entry(reason).or_insert(0) += 1;
    }

    pub(super) fn entries(&self, seen: &[VisiblePlayer]) -> Vec<WardrobeEvent> {
        if !self.enabled {
            return Vec::new();
        }
        seen.iter()
            .filter_map(|p| {
                let entry = self.active.get(&PlayerId(p.id))?;
                // 仅在玩家曾分享过或重连换代时下发，避免未启用造型分享的会话在首帧多带 0xA6。
                let notable = entry.join > 1 || entry.seq > 0 || entry.look.is_some();
                (!entry.exhausted && notable).then(|| WardrobeEvent {
                    version: WARDROBE_VERSION,
                    player: p.id,
                    join: entry.join,
                    seq: entry.seq,
                    look: entry.look.clone(),
                })
            })
            .collect()
    }
}

/// 上次发给某个观察者的造型列表与时刻。
#[derive(Default)]
pub(super) struct Told {
    last: Vec<WardrobeEvent>,
    at_ms: u64,
}

impl Told {
    fn news(
        &mut self,
        enabled: bool,
        now: Vec<WardrobeEvent>,
        ms: u64,
    ) -> Option<WardrobeSnapshot> {
        if !enabled {
            if self.last.is_empty() {
                return None;
            }
            self.last.clear();
            self.at_ms = ms;
            return Some(WardrobeSnapshot {
                full: true,
                entries: Vec::new(),
            });
        }
        let repeat = !now.is_empty() && ms.saturating_sub(self.at_ms) >= REPEAT_MS;
        if now == self.last && !repeat {
            return None;
        }
        self.at_ms = ms;
        self.last.clone_from(&now);
        Some(WardrobeSnapshot {
            full: true,
            entries: now,
        })
    }
}

impl AuthorityState {
    pub(super) fn wardrobe_on_join(&mut self, id: PlayerId) {
        self.presence.6.on_join(id);
    }

    pub(super) fn wardrobe_on_leave(&mut self, id: PlayerId) {
        self.presence.6.on_leave(id);
    }

    pub(super) fn wardrobe_entries(&self, seen: &[VisiblePlayer]) -> Vec<WardrobeEvent> {
        self.presence.6.entries(seen)
    }

    pub(super) fn wardrobe_news(
        &mut self,
        id: PlayerId,
        seen: &[VisiblePlayer],
    ) -> Option<WardrobeSnapshot> {
        let enabled = self.presence.6.enabled();
        let now = self.presence.6.entries(seen);
        let ms = self.server.started.elapsed().as_millis() as u64;
        self.presence
            .0
            .get_mut(&id)?
            .told_wardrobe
            .news(enabled, now, ms)
    }

    pub(super) fn set_wardrobe_raw(&mut self, ticket: &[u8; 32], raw: &[u8]) -> WardrobeReply {
        if !self.presence.6.enabled() {
            self.presence.6.note_reject("disabled");
            return WardrobeReply::Disabled;
        }
        let Some((id, generation)) = self.grants.authorize_any(ticket) else {
            self.presence.6.note_reject("unauthorized");
            return WardrobeReply::Rejected;
        };
        let digest = hash_ticket(ticket);
        let live_match =
            self.presence.0.get(&id).is_some_and(|e| {
                e.generation == generation && e.digest == digest && self.live(id, e)
            });
        if !live_match {
            self.presence.6.note_reject("not_joined");
            return WardrobeReply::Rejected;
        }
        let Ok(choice) = WardrobeChoice::decode(raw) else {
            self.presence.6.note_reject("invalid_payload");
            return WardrobeReply::Rejected;
        };
        let Some(entry) = self.presence.6.active.get_mut(&id) else {
            self.presence.6.note_reject("join_exhausted");
            return WardrobeReply::Disabled;
        };
        if entry.exhausted {
            self.presence.6.note_reject("seq_exhausted");
            return WardrobeReply::Disabled;
        }
        if choice.look == entry.look {
            return WardrobeReply::Accepted {
                join: entry.join,
                seq: entry.seq,
            };
        }
        let Some(next_seq) = entry.seq.checked_add(1) else {
            entry.look = None;
            entry.exhausted = true;
            self.presence.6.note_reject("seq_exhausted");
            self.notify_players_changed();
            return WardrobeReply::Disabled;
        };
        entry.look = choice.look;
        entry.seq = next_seq;
        let reply = WardrobeReply::Accepted {
            join: entry.join,
            seq: entry.seq,
        };
        self.notify_players_changed();
        reply
    }

    pub(super) fn wardrobe_snapshot_for(
        &self,
        ticket: &[u8; 32],
        scope: &crate::dimension::DimScope,
    ) -> anyhow::Result<Option<WardrobeSnapshot>> {
        let (id, _) = self
            .grants
            .authorize_any(ticket)
            .ok_or_else(|| anyhow::anyhow!("wardrobe access denied"))?;
        self.route
            .dims
            .admit(id, scope)
            .map_err(|r| anyhow::Error::from(r.status()))?;
        if !self.presence.6.enabled() {
            return Ok(None);
        }
        let seen = self.visible(id, ticket);
        Ok(Some(WardrobeSnapshot {
            full: true,
            entries: self.wardrobe_entries(&seen),
        }))
    }
}
