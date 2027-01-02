//! 测试用：让玩家直接在线。

use super::*;

impl AuthorityState {
    /// 不经租约往返，直接让持 `[编号; 32]` 票据的玩家在线并站到 `feet`。
    pub(in crate::authority) fn stand_for_test<F: Into<f64>>(
        &mut self,
        id: PlayerId,
        feet: [F; 3],
    ) {
        let ms = self.server.started.elapsed().as_millis() as u64;
        let pose = PlayerPose {
            feet: feet.map(Into::into),
            ..Default::default()
        };
        let entry = Entry {
            digest: hash_ticket(&[id.0 as u8; 32]),
            generation: 1,
            lease: 1,
            last_ms: ms,
            last_input: PlayerMove::default(),
            pose,
            published: true,
            budget: Budget::new(ms),
            told: Default::default(),
            told_armor: Default::default(),
            told_dig: Default::default(),
            told_locator: Default::default(),
            told_wardrobe: Default::default(),
            dig: None,
            walk: Default::default(),
            rel_vel: [0.0; 3],
            last_time_ms: self.world.now_ms(),
            version: 0,
            mode: mw_wire::MotionMode::Passive,
        };
        self.presence.0.insert(id, entry);
        self.wardrobe_on_join(id);
    }

    /// 测试用：把已在线玩家设为站在指定附着空间上。
    pub(in crate::authority) fn board_for_test(
        &mut self,
        id: PlayerId,
        aboard: crate::authority::Aboard,
    ) {
        if let Some(entry) = self.presence.0.get_mut(&id) {
            entry.pose.aboard = Some(aboard);
        }
    }
}
