//! 从 `remote_life` 拆出：`apply_remote_scene_for_box`、`remote_vacuum_publication`、`revoke_remote_scene` 等。

use super::*;

impl VoxelGame {
    /// 与 [Self::apply_remote_scene] 一样装入权威场景。窗口开着的吸物箱附近若有掉落
    /// 消失或变少，通知宿主合并刷新请求。仅移动、加量、旧版或远处的场景不触发。
    pub fn apply_remote_scene_for_box(
        &mut self,
        pos: ChunkPos,
        revision: u64,
        terrain: Chunk,
        drops: impl IntoIterator<Item = RemoteDrop>,
        _open_box: Option<BlockPos>,
    ) -> bool {
        #[cfg(feature = "factory")]
        let watch = _open_box.filter(|&at| self.is_vacuum_chest(at)).map(|p| {
            (
                [p.x, p.y, p.z],
                mw_logistics::logistics_misc_later::VACUUM_RANGE as u32,
            )
        });
        #[cfg(not(feature = "factory"))]
        let watch: Option<([Coord; 3], u32)> = None;
        let Some(state) = &mut self.remote_life else {
            return false;
        };
        if state.scenes.get(&pos).is_some_and(|r| *r > revision) {
            if self.dim.streamer.draws(pos) {
                self.dim.streamer.mark_diag_shown(pos);
            }
            return false;
        }
        let items = &self.dim.simulation.state().base.items;
        state.scenes.insert(pos, revision);
        let old = replace_chunk_drops(state, pos, revision, items, drops, watch);
        let reduced = old.into_iter().any(|(id, count)| {
            state
                .drops
                .get(&id)
                .is_none_or(|(_, _, pile)| pile.count < count)
        });
        self.apply_remote_chunk(pos, terrain);
        reduced && self.remote_vacuum_publication(revision, _open_box)
    }

    /// 短暂的掉落可能在两份场景之间就已入箱。在线列表携带的全局发布号也包含这些提交。
    /// 只在窗口开着吸物箱且见到新发布号时请求一次内容，与场景差量共享去重记录。
    pub fn remote_vacuum_publication(
        &mut self,
        revision: u64,
        _open_box: Option<BlockPos>,
    ) -> bool {
        let Some(state) = &mut self.remote_life else {
            return false;
        };
        if revision <= state.vacuum_revision {
            return false;
        }
        state.vacuum_revision = revision;
        #[cfg(feature = "factory")]
        {
            _open_box.is_some_and(|at| self.is_vacuum_chest(at))
        }
        #[cfg(not(feature = "factory"))]
        {
            false
        }
    }

    /// 授权撤销后清理区块及其剩余驻留。
    pub fn revoke_remote_scene(&mut self, pos: ChunkPos) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        state.scenes.remove(&pos);
        state.spectacles.remove(&pos);
        state.bobbers.remove(&pos);
        state.forget_windows(pos);
        state.drops.retain(|_, (p, _, _)| *p != pos);
        state.drop_meta.retain(|_, e| e.chunk != pos);
        let (r, m, h, d) = (
            &mut state.records,
            &mut state.motions,
            &mut state.hurt_seqs,
            &mut state.down_actors,
        );
        let revoked = state.deaths.revoke_chunk(pos, r, m, h, d);
        state
            .eco_meta
            .retain(|id, _| state.records.contains_key(id));
        state.crew.forget(pos);
        self.forget_remote_chunk(pos);
        for id in revoked {
            self.dim.actors.motions.forget_actor(id);
        }
    }

    /// 切换连接时放弃跨连接的修订和驻留，保留最后一份冻结的天空。
    pub fn reset_remote_life(&mut self) {
        self.clear_spectate();
        self.life.spectate_attack_was_held = false;
        if let Some(state) = &mut self.remote_life {
            *state = RemoteLife::default();
            self.forget_guns();
            self.forget_vehicles();
        }
    }
}
