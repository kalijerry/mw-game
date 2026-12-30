//! 服务端无核心下落体接线：把物理域上报的悬空重力方块簇交给车队，失败退回逐格兜底。
use super::yard::Yard;
use super::Decks;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::{group, ChunkEdits};
use anyhow::{Context, Result};
use mw_fleet::{decode_note, Outcome, Stop};
use mw_mod_voxel_sim::{FallMode, Pos};
use mw_space_store::SpaceKey;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, AIR};
use std::collections::BTreeSet;

/// 与 `mw-fleet` 附加数据扩展区一致的无核心下落体标记。
const LOOSE_TAG: &[u8] = b"mw:loose\0";

impl Yard {
    /// 这个空间是否由 [`mw_fleet::Fleet::loose`] 创建。
    pub(super) fn is_loose(&self, key: SpaceKey) -> bool {
        self.loose_keys.contains(&key)
    }

    /// 是否有已经停稳、等待放回地面的无核心下落体。
    pub(super) fn has_settled_loose(&self) -> bool {
        self.fleet.wrecks().iter().any(|k| self.is_loose(*k))
    }

    /// 清理已离开车队的下落体编号。
    pub(super) fn prune_loose(&mut self) {
        self.loose_keys.retain(|k| self.fleet.pose(*k).is_some());
    }
}

impl Decks {
    /// 从载具附加数据恢复无核心下落体编号集合。
    pub(super) fn restore_loose_keys(&self, yard: &mut Yard) {
        yard.loose_keys = yard
            .fleet
            .keys()
            .filter(|k| {
                self.spaces
                    .get(*k)
                    .and_then(|s| decode_note(s.note()).ok().flatten())
                    .is_some_and(|n| n.extensions.starts_with(LOOSE_TAG))
            })
            .collect();
    }
}

impl AuthorityState {
    /// 停稳的残骸放回地上，放不下的拆成掉落物。载具残骸只落在人人都能改的区块里，无核心下落体不受领地过滤。
    pub(super) fn clear_wrecks(&mut self, only_loose: bool) -> Result<()> {
        let Some(yard) = self.decks.yard.as_ref() else {
            return Ok(());
        };
        let grants = &self.grants;
        let around: BTreeSet<ChunkPos> = yard
            .fleet
            .wrecks()
            .into_iter()
            .flat_map(|k| {
                let is_loose = yard.is_loose(k);
                self.decks
                    .landing(k)
                    .into_iter()
                    .filter(move |c| is_loose || (!only_loose && grants.everyone_owns(*c)))
            })
            .collect();
        if around.is_empty() {
            return Ok(());
        }
        let mut world = self.piece_of_world(&around)?;
        let blocks = self.deck_blocks()?;
        let wrecks = self.wreck_candidates(false);
        let pre_poses = self.space_drop_poses();
        let decks = &mut self.decks;
        let yard = decks.yard.as_mut().context("fleet missing")?;
        let free = |b| mw_world::fluid::replaceable(&*blocks, b) || blocks.is_liquid(b);
        let mut out = Outcome::default();
        let cleared = yard
            .fleet
            .clear_wrecks(&mut world, &mut decks.spaces, &yard.catalog, &free);
        yard.prune_loose();
        out.lost = cleared.lost;
        self.stage_destroyed_wrecks(wrecks);
        let mut drops = self.missing_space_drops_payload(&pre_poses);
        for parked in cleared.parked {
            self.commit_landed_with_drops(None, &world, &parked.moved, parked.turn, drops.take())?;
        }
        self.settle_with_drops(None, &ChunkEdits::new(), &out, drops)
    }

    /// 启用车队并将重力方块切到刚体真实下落（`FallMode::Bodies`）。
    pub(in crate::authority) fn enable_loose_bodies(&mut self) -> Result<()> {
        self.dim.decks.ready(&self.catalog.block_names)?;
        self.wildlife.set_fall_mode(FallMode::Bodies);
        Ok(())
    }

    /// 将物理域本步移交的悬空重力方块簇搬进车队；
    /// 瞬态失败（配额满、区块暂未载入或格子已被改写）延后重试，仅受锁或不可搬运方块退回 `fall_in_grid`。
    pub(in crate::authority) fn launch_loose(
        &mut self,
        clusters: Vec<Vec<(Pos, BlockId)>>,
    ) -> Result<()> {
        if clusters.is_empty() {
            return Ok(());
        }
        let mut deferred = Vec::new();
        let mut fallback = Vec::new();
        if self.dim.decks.ready(&self.catalog.block_names).is_err() {
            fallback.extend(clusters.iter().flat_map(|c| c.iter().map(|&(p, _)| p)));
            self.wildlife.fall_in_grid(&fallback);
            return Ok(());
        }
        for cluster in clusters {
            let cells: Vec<(BlockPos, BlockId)> = cluster
                .iter()
                .map(|&(p, b)| (BlockPos::new(p[0], p[1], p[2]), b))
                .collect();
            let chunks: BTreeSet<ChunkPos> = cells.iter().map(|(p, _)| p.chunk()).collect();
            let Ok(mut world) = self.piece_of_world(&chunks) else {
                deferred.extend(cluster.iter().map(|&(p, _)| p));
                continue;
            };
            if cells.iter().any(|&(p, b)| world.block(p) != Some(b)) {
                deferred.extend(cluster.iter().map(|&(p, _)| p));
                continue;
            }
            let outcome = {
                let decks = &mut self.decks;
                let Some(yard) = decks.yard.as_mut() else {
                    fallback.extend(cluster.iter().map(|&(p, _)| p));
                    continue;
                };
                match yard
                    .fleet
                    .loose(&mut world, &mut decks.spaces, &yard.catalog, &cells)
                {
                    Ok(key) => {
                        yard.loose_keys.insert(key);
                        Ok(())
                    }
                    Err(err) => Err((
                        err,
                        cells.iter().all(|&(_, b)| yard.catalog.cell(b).is_some()),
                    )),
                }
            };
            match outcome {
                Ok(()) => {}
                Err((Stop::Empty, _)) => continue,
                Err((Stop::Busy | Stop::Unloaded(_) | Stop::TooMany, _))
                | Err((Stop::OutOfRange, true)) => {
                    deferred.extend(cluster.iter().map(|&(p, _)| p));
                    continue;
                }
                Err(_) => {
                    fallback.extend(cluster.iter().map(|&(p, _)| p));
                    continue;
                }
            }
            let air_sets: Vec<(Pos, BlockId)> = cluster.iter().map(|&(p, _)| (p, AIR)).collect();
            self.commit_decks(None, &group(&air_sets), Vec::new())?;
        }
        if !deferred.is_empty() {
            self.wildlife.defer_loose(&deferred);
        }
        if !fallback.is_empty() {
            self.wildlife.fall_in_grid(&fallback);
        }
        Ok(())
    }
}

#[cfg(test)]
mod partial_edit_tests {
    use super::super::loose_tests::{block_at, host_3x3, tick, SAND};
    use mw_world::{BlockPos, AIR};

    #[test]
    fn partial_cluster_changed_same_frame_defers_and_launches_survivor_as_rigid_body() {
        let destroyed = BlockPos::new(6, 7, 6);
        let survivor = BlockPos::new(6, 8, 6);
        // 模拟同帧先聚类出 [destroyed, survivor]，随后爆炸把 destroyed 炸成空气。
        let mut st = host_3x3(&[(survivor, SAND)]);
        assert_eq!(block_at(&st, destroyed), AIR);
        st.launch_loose(vec![vec![
            ([destroyed.x, destroyed.y, destroyed.z], SAND),
            ([survivor.x, survivor.y, survivor.z], SAND),
        ]])
        .unwrap();
        assert_eq!(block_at(&st, survivor), SAND, "未通过校验时不立即改动地形");

        // 下一拍延后重聚类：存活格 survivor 进入刚体物理，不退回逐格落格。
        let mut saw_rigid = false;
        for _ in 0..80 {
            tick(&mut st, 50);
            if st.decks.yard.as_ref().is_some_and(|y| !y.fleet.is_empty()) {
                saw_rigid = true;
            }
            if block_at(&st, BlockPos::new(6, 1, 6)) == SAND
                && st.decks.yard.as_ref().unwrap().fleet.is_empty()
            {
                break;
            }
        }
        assert!(saw_rigid, "同帧部分格被炸毁后，存活沙块应重聚类走刚体下落");
        assert_eq!(block_at(&st, survivor), AIR);
        assert_eq!(block_at(&st, BlockPos::new(6, 1, 6)), SAND);
    }
}
