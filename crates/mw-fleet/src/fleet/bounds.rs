//! 从 `fleet` 拆出：`bounds`、`status`、`control` 等。

use super::*;

impl Fleet {
    /// 占着空间里的哪个范围，两头都包含。
    #[must_use]
    pub fn bounds(&self, key: SpaceKey) -> Option<([i32; 3], [i32; 3])> {
        self.berths.get(&key).map(|b| b.bounds)
    }

    /// 仪表盘。冻结时没有；联机镜像返回服务端下发的权威遥测快照。
    #[must_use]
    pub fn status(&self, key: SpaceKey) -> Option<Status> {
        match &self.berths.get(&key)?.state {
            State::Live(id) => self.physics.status(*id),
            State::Mirrored(pose, spin) => spin.telemetry.map(|t| t.to_status(pose.at[1] as f32)),
            State::Frozen(..) => None,
        }
    }

    /// 驾驶。没人开时交一份默认的，等于拉手刹。
    ///
    /// 马上生效，之前用 [`Fleet::plan`] 排好的作废。
    pub fn control(&mut self, key: SpaceKey, controls: Controls) {
        self.helms.remove(&key);
        self.set_levers(key, controls);
    }

    pub(crate) fn set_levers(&mut self, key: SpaceKey, controls: Controls) {
        let Some(b) = self.berths.get_mut(&key) else {
            return;
        };
        match &mut b.state {
            State::Live(id) => self.physics.control(*id, controls),
            State::Frozen(_, memory) => memory.controls = clean_controls(controls),
            State::Mirrored(..) => {}
        }
    }

    /// 在物理世界里的编号；冻结和镜像的没有。
    pub(crate) fn live(&self, key: SpaceKey) -> Option<Body> {
        match self.berths.get(&key)?.state {
            State::Live(id) => Some(id),
            State::Frozen(..) | State::Mirrored(..) => None,
        }
    }

    /// 驾驶员此刻的操作，没人开时是默认的。
    #[must_use]
    pub fn controls(&self, key: SpaceKey) -> Option<Controls> {
        match &self.berths.get(&key)?.state {
            State::Live(id) => self.physics.controls(*id),
            State::Frozen(_, memory) => Some(memory.controls),
            State::Mirrored(_, spin) => Some(spin.controls),
        }
    }

    /// 设置本物理步参与内甲板接触与摩擦求解的旋转大环列表。
    pub fn set_ring_decks(&mut self, decks: Vec<RingDeck>) {
        self.physics.set_ring_decks(decks);
    }

    /// 清空当前注册的旋转大环列表。
    pub fn clear_ring_decks(&mut self) {
        self.physics.set_ring_decks(Vec::new());
    }

    /// 最近一次物理步产生的全部内甲板接触求解快照。
    #[must_use]
    pub fn last_deck_contacts(&self) -> Vec<DeckContactReport> {
        self.physics.last_deck_contacts()
    }

    /// 世界的一格变了。
    pub fn ground_changed(&mut self, at: BlockPos) {
        if !self.berths.is_empty() {
            self.physics.ground_changed(at);
        }
    }

    /// 整块地形装入或卸载了。
    pub fn ground_chunk_changed(&mut self, pos: mw_world::ChunkPos) {
        self.physics.ground_chunk_changed(pos);
    }

    /// 地形事件流水溢出后重装所有已装入的块。
    pub fn ground_reset(&mut self) {
        self.physics.ground_reset();
    }

    /// 液体等非实心变化只叫醒附近的载具，不重装地形碰撞体。
    pub fn wake_ground(&mut self, at: BlockPos) {
        if !self.berths.is_empty() {
            self.physics.wake_ground(at);
        }
    }

    /// 立即移除载具及其物理体、操控队列、待结算炮弹与装甲侧车，不把方块放回世界。
    pub fn discard(&mut self, spaces: &mut mw_space_store::Spaces, key: SpaceKey) -> bool {
        let Some(berth) = self.berths.remove(&key) else {
            return false;
        };
        if let State::Live(id) = berth.state {
            self.physics.remove(id);
        }
        self.helms.remove(&key);
        self.fitted.remove(&key);
        self.armor.remove(&key);
        self.shells.retain(|(k, _)| *k != key);
        spaces.remove(key);
        true
    }
}
