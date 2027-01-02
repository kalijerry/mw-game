//! 同步其他玩家正在挖掘的方块裂纹进度：变更即下发并节流推送（`MWV2`），超时或挖空自动清除。
use super::{AuthorityState, PlayerId, PlayerPath, Presence, VisiblePlayer};
use crate::dimension::DimScope;
use anyhow::Result;
use mw_wire::{DigList, DigMark, MoveMeta};
use mw_world::{BlockPos, AIR};

/// 客户端停报超过该时间（毫秒）后自动清除裂纹，防丢包残留。
pub(super) const DIG_STALE_MS: u64 = 1500;
/// 补发间隔，回执丢失时靠它补上。
const REPEAT_MS: u64 = 2000;
/// 单名玩家相邻两次非停挖 `MWV2` 主动推送的最小间隔（毫秒），防止高频翻转阶段放大广播。
pub(super) const DIG_PUSH_COOLDOWN_MS: u64 = 75;
/// 主世界允许转发的最大挖掘距离（略大于客户端触达上限，容忍延迟误差）。
const MAX_DIG_REACH: f64 = 12.0;

/// 服务端保存的单名玩家挖掘状态与上次主动推送时刻。
#[derive(Clone, Copy, Debug)]
pub(super) struct DigState {
    mark: DigMark,
    updated_ms: u64,
    pushed_ms: u64,
}

/// 上次告诉这个客户端的挖掘名单和时刻。
#[derive(Default)]
pub(super) struct Told {
    list: DigList,
    at_ms: u64,
}

impl Told {
    fn news(&mut self, now: DigList, ms: u64) -> Option<DigList> {
        let repeat = !now.is_empty() && ms.saturating_sub(self.at_ms) >= REPEAT_MS;
        if now == self.list && !repeat {
            return None;
        }
        self.at_ms = ms;
        self.list.clone_from(&now);
        Some(now)
    }
}

impl AuthorityState {
    /// 携带可选挖掘进度更新（`0xA4`）的路径核对入口。
    pub(super) fn follow_path_with_dig(
        &mut self,
        ticket: &[u8; 32],
        scope: &DimScope,
        path: &PlayerPath,
        meta: Option<&MoveMeta>,
        dig: Option<Option<DigMark>>,
    ) -> Result<(Presence, Option<MoveMeta>)> {
        let out = self.follow_path_ext(ticket, scope, path, meta)?;
        if let Some((id, _)) = self.grants.authorize_any(ticket) {
            let now = self.server.started.elapsed().as_millis() as u64;
            self.record_dig(id, dig, now);
        }
        Ok(out)
    }

    /// 校验并记录一名玩家上报的挖掘进度；停挖与起挖立即推送，连续阶段变更按冷却节流推送。
    pub(super) fn record_dig(&mut self, id: PlayerId, update: Option<Option<DigMark>>, now: u64) {
        let Some(next_raw) = update else { return };
        let next = next_raw.filter(|mark| self.accept_dig(id, *mark));
        let Some(entry) = self.presence.0.get_mut(&id) else {
            return;
        };
        let prev = entry.dig;
        let should_push = match (prev, next) {
            (None, None) => false,
            (Some(_), None) => {
                entry.dig = None;
                true
            }
            (None, Some(mark)) => {
                entry.dig = Some(DigState {
                    mark,
                    updated_ms: now,
                    pushed_ms: now,
                });
                true
            }
            (Some(old), Some(mark)) if old.mark == mark => {
                entry.dig = Some(DigState {
                    updated_ms: now,
                    ..old
                });
                false
            }
            (Some(old), Some(mark)) => {
                let due = now.saturating_sub(old.pushed_ms) >= DIG_PUSH_COOLDOWN_MS;
                let pushed_ms = if due { now } else { old.pushed_ms };
                entry.dig = Some(DigState {
                    mark,
                    updated_ms: now,
                    pushed_ms,
                });
                due
            }
        };
        if should_push {
            self.notify_players_changed();
        }
    }

    fn accept_dig(&self, id: PlayerId, mark: DigMark) -> bool {
        let Some(entry) = self.presence.0.get(&id).filter(|e| e.published) else {
            return false;
        };
        if !self.live(id, entry) {
            return false;
        }
        if let Some(space) = mark.space {
            return self.decks.has_space(mw_space_store::SpaceKey(space));
        }
        let pose = self.pose_now(id, entry);
        let eye = [pose.feet[0], pose.feet[1] + 1.6, pose.feet[2]];
        let dx = mark.cell[0] as f64 + 0.5 - eye[0];
        let dy = mark.cell[1] as f64 + 0.5 - eye[1];
        let dz = mark.cell[2] as f64 + 0.5 - eye[2];
        if dx * dx + dy * dy + dz * dz > MAX_DIG_REACH * MAX_DIG_REACH {
            return false;
        }
        // 已成空气或区块未加载则不转发，不必等停挖包到达。
        self.block_at(mark.cell).is_some_and(|b| b != AIR)
    }

    /// 按当前可见玩家与区块权限过滤出新鲜的挖掘裂纹名单（按玩家号升序）。
    pub(super) fn dig_list(&self, ticket: &[u8; 32], seen: &[VisiblePlayer]) -> DigList {
        let now = self.server.started.elapsed().as_millis() as u64;
        self.dig_list_at(ticket, seen, now)
    }

    fn dig_list_at(&self, ticket: &[u8; 32], seen: &[VisiblePlayer], now: u64) -> DigList {
        seen.iter()
            .filter_map(|p| {
                let entry = self.presence.0.get(&PlayerId(p.id))?;
                let state = entry.dig?;
                if now.saturating_sub(state.updated_ms) >= DIG_STALE_MS {
                    return None;
                }
                if state.mark.space.is_none() {
                    let chunk =
                        BlockPos::new(state.mark.cell[0], state.mark.cell[1], state.mark.cell[2])
                            .chunk();
                    self.grants.authorize(ticket, chunk)?;
                    if self.block_at(state.mark.cell) == Some(AIR) {
                        return None;
                    }
                }
                Some((p.id, state.mark))
            })
            .collect()
    }

    pub(super) fn dig_news(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        seen: &[VisiblePlayer],
    ) -> Option<DigList> {
        let now = self.dig_list(ticket, seen);
        let ms = self.server.started.elapsed().as_millis() as u64;
        self.presence.0.get_mut(&id)?.told_dig.news(now, ms)
    }
}

/// 构造不带其他玩家列表和扩展段的最小回执（入场、续约、离场共用）。
pub(super) fn quiet_presence(
    lease: u64,
    sequence: u64,
    turn: u32,
    pose: mw_wire::PlayerPose,
) -> Presence {
    Presence {
        lease,
        sequence,
        turn,
        pose,
        players: Vec::new(),
        held: None,
        armor: None,
        why: None,
        dig: None,
        locator: None,
        wardrobe: None,
    }
}

#[cfg(test)]
mod tests;
