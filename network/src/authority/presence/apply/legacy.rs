//! 旧大环载具存档玩家的恢复逻辑（从 `apply.rs` 拆出控制单文件行数）。

use super::super::{aboard, AuthorityState, PlayerPose};
use mw_wire::MotionMode;

impl AuthorityState {
    pub(super) fn restore_legacy_ring(
        &mut self,
        id: mw_session::PlayerId,
        ms: u64,
    ) -> Option<(PlayerPose, [f32; 3], MotionMode, u64)> {
        if !self.decks.saved_players.is_empty() {
            return None;
        }
        let chosen = self
            .decks
            .legacy
            .players
            .iter()
            .find_map(|(&key, legacy)| {
                let deck = self.decks.at(key.0, ms)?;
                let local = deck
                    .placed
                    .grid
                    .unwind(legacy.player.carried.pos.to_array());
                let aboard = crate::authority::Aboard {
                    space: key.0,
                    feet: local.map(|v| v as f32),
                    yaw: legacy.player.carried.look.yaw,
                    pitch: legacy.player.carried.look.pitch,
                };
                aboard::held_check(self, &deck, &aboard)
                    .then(|| (key, deck.placed.point_out(local), aboard))
            })?;
        let (key, feet, aboard) = chosen;
        let legacy = self.decks.legacy.players.remove(&key)?;
        if let Some(notice) = legacy.notice {
            self.decks.legacy.notices.retain(|n| n != &notice);
            self.decks.tell(id, notice);
        }
        let pose = PlayerPose {
            feet,
            yaw: legacy.player.carried.look.yaw,
            pitch: legacy.player.carried.look.pitch,
            aboard: Some(aboard),
            lift: None,
            crouching: legacy.player.crouching,
            prone: false,
            swinging: false,
            hand: Default::default(),
        };
        Some((
            pose,
            legacy.player.carried.vel.to_array(),
            MotionMode::Passive,
            0,
        ))
    }
}
