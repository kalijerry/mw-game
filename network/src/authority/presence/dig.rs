//! 同步其他玩家正在挖掘的方块裂纹进度：变更即下发并主动推送（`MWV2`），超时或挖空自动清除。
use super::{AuthorityState, PlayerId, PlayerPath, Presence, VisiblePlayer};
use crate::dimension::DimScope;
use anyhow::Result;
use mw_wire::{DigList, DigMark, MoveMeta};
use mw_world::{BlockPos, AIR};

/// 客户端停报超过该时间（毫秒）后自动清除裂纹，防丢包残留。
pub(super) const DIG_STALE_MS: u64 = 1500;
/// 补发间隔，回执丢失时靠它补上。
const REPEAT_MS: u64 = 2000;
/// 主世界允许转发的最大挖掘距离（略大于客户端触达上限，容忍延迟误差）。
const MAX_DIG_REACH: f64 = 12.0;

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
            let now = self.started.elapsed().as_millis() as u64;
            self.record_dig(id, dig, now);
        }
        Ok(out)
    }

    /// 校验并记录一名玩家上报的挖掘进度；变化时立即触发 `MWV2` 主动推送。
    pub(super) fn record_dig(&mut self, id: PlayerId, update: Option<Option<DigMark>>, now: u64) {
        let Some(next_raw) = update else { return };
        let next = next_raw.filter(|mark| self.accept_dig(id, *mark));
        let Some(entry) = self.presence.0.get_mut(&id) else {
            return;
        };
        let prev = entry.dig.map(|(m, _)| m);
        entry.dig = next.map(|m| (m, now));
        if prev != next {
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
        if mark.space.is_some() {
            return true;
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
        let now = self.started.elapsed().as_millis() as u64;
        self.dig_list_at(ticket, seen, now)
    }

    fn dig_list_at(&self, ticket: &[u8; 32], seen: &[VisiblePlayer], now: u64) -> DigList {
        seen.iter()
            .filter_map(|p| {
                let entry = self.presence.0.get(&PlayerId(p.id))?;
                let (mark, updated) = entry.dig?;
                if now.saturating_sub(updated) >= DIG_STALE_MS {
                    return None;
                }
                if mark.space.is_none() {
                    let chunk = BlockPos::new(mark.cell[0], mark.cell[1], mark.cell[2]).chunk();
                    self.grants.authorize(ticket, chunk)?;
                    if self.block_at(mark.cell) == Some(AIR) {
                        return None;
                    }
                }
                Some((p.id, mark))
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
        let ms = self.started.elapsed().as_millis() as u64;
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::{hash_ticket, PlayerMove, TerrainModule};
    use mw_runtime::{ModuleSet, WorldConfig};
    use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
    use std::sync::Arc;

    #[test]
    fn dig_list_goes_out_on_change_repeats_and_clears() {
        let mut told = Told::default();
        let mark = vec![(
            2,
            DigMark {
                space: None,
                cell: [3, 1, 0],
                stage: 4,
            },
        )];
        assert_eq!(told.news(Vec::new(), 10), None);
        assert_eq!(told.news(mark.clone(), 20), Some(mark.clone()));
        assert_eq!(told.news(mark.clone(), 90), None);
        assert_eq!(told.news(mark.clone(), 90 + REPEAT_MS), Some(mark.clone()));
        assert_eq!(told.news(Vec::new(), 3000), Some(Vec::new()));
        assert_eq!(told.news(Vec::new(), 9000), None);
    }

    #[test]
    fn authority_relays_dig_stages_and_rejects_far_or_air_targets() -> Result<()> {
        let origin = ChunkPos::new(0, 0, 0);
        let mut terrain = Chunk::default();
        terrain.set(LocalPos::new(0, 0, 0), BlockId(1));
        terrain.set(LocalPos::new(2, 1, 0), BlockId(1));
        terrain.set(LocalPos::new(3, 1, 0), BlockId(1));
        let names = Arc::new(NameTable::from_names(vec![
            "base:air".into(),
            "base:stone".into(),
        ]));
        let mut modules = ModuleSet::new();
        modules.add(TerrainModule::new(
            (*names).clone(),
            [(origin, terrain)].into(),
        ));
        let world = modules.build(WorldConfig::default()).unwrap();
        let mut st = AuthorityState::for_test(
            world,
            names.clone(),
            names,
            Default::default(),
            Default::default(),
        );
        let (a, b) = ([10; 32], [11; 32]);
        for (ticket, id) in [(a, 1), (b, 2)] {
            st.grants
                .grant(hash_ticket(&ticket), PlayerId(id), 1, origin)?;
            let join = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
            let input = PlayerMove {
                lease: join.lease,
                sequence: 1,
                pose: Some(join.pose),
            };
            st.update_presence(&ticket, &DimScope::main(), input)?;
        }
        let now = st.started.elapsed().as_millis() as u64;
        let seen = st.visible(PlayerId(1), &a);
        let stone = DigMark {
            space: None,
            cell: [3, 1, 0],
            stage: 2,
        };
        st.record_dig(PlayerId(2), Some(Some(stone)), now);
        assert_eq!(st.dig_news(PlayerId(1), &a, &seen), Some(vec![(2, stone)]));
        assert_eq!(st.dig_news(PlayerId(1), &a, &seen), None);

        // 裂纹加深触发更新。
        let deeper = DigMark { stage: 7, ..stone };
        st.record_dig(PlayerId(2), Some(Some(deeper)), now + 100);
        assert_eq!(st.dig_news(PlayerId(1), &a, &seen), Some(vec![(2, deeper)]));

        // 过远目标和空气格被忽略并清除。
        let far = DigMark {
            cell: [500, 1, 0],
            ..deeper
        };
        st.record_dig(PlayerId(2), Some(Some(far)), now + 200);
        assert_eq!(st.dig_news(PlayerId(1), &a, &seen), Some(Vec::new()));

        st.record_dig(PlayerId(2), Some(Some(deeper)), now + 250);
        assert_eq!(st.dig_news(PlayerId(1), &a, &seen), Some(vec![(2, deeper)]));
        let air = DigMark {
            cell: [4, 5, 0],
            ..deeper
        };
        st.record_dig(PlayerId(2), Some(Some(air)), now + 300);
        assert_eq!(st.dig_news(PlayerId(1), &a, &seen), Some(Vec::new()));

        // 超时自动失效。
        st.record_dig(PlayerId(2), Some(Some(deeper)), now + 350);
        assert_eq!(st.dig_list_at(&a, &seen, now + 350), vec![(2, deeper)]);
        assert!(st
            .dig_list_at(&a, &seen, now + 350 + DIG_STALE_MS)
            .is_empty());
        Ok(())
    }
}
