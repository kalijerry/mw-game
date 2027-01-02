//! 服务端的物理宿主：流体、下落与支撑由 `mw-mod-voxel-sim` 独占，本文件只做接线。
//!
//! - 时间：模拟线程每个固定步长把世界毫秒时钟交给 [`PhysicsState::advance`]，
//!   流体每 50 ms、下落与支撑每 60 ms 一步，补算与预算上限见域包，结果与调度频率无关。
//! - 写格子：拟议的格子变化经 `land_bulk` 先落交接日志再一次提交（要么全成要么全不成），区块修订与发布、落盘与玩家编辑走同一条路径。
//! - 观察：玩家与管理命令改了区块（区块修订变了）时，与上次见到的内容逐格比对，
//!   只通知真变了的格子，跨区块边缘的邻格由域包处理；物理自己写的内容当场记下，不会自己触发自己。
//!   新装载的区块按单机的区块载入规则排队，卸载的区块丢弃其中的待查项。
//! - 存档：状态域 `base_voxel_sim`（存储域名不许冒号，载荷即 `base:voxel_sim` v1，与单机同名同字节），
//!   没有该域或读不出时按旧档方式从已装载区块重建，队列只是可重建的派生数据。
//! - 与单机不同：碎掉的方块不产生掉落物，也不处理木门另一半，掉落与门由地形与掉落域的负责方接入。

use super::physics_view::{Cells, PhysicsBlocks};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_environment::EnvironmentRead;
use mw_mod_voxel_sim::{decode_v1, encode_v1, FallMode, PhysicsState, Pos};
use mw_runtime::StateStore;
use mw_world::{snow_steps, snowfall, snowmelt, BlockId, Chunk, ChunkPos, Coord, LocalPos};
use mw_worldgen::water_tone::precipitation_at;
use std::collections::BTreeMap;
use std::sync::Arc;
mod hazards;
mod step_physics;

/// 物理状态的存储域名，与单机宿主一致。
pub(super) const PHYSICS_DOMAIN: &str = "base_voxel_sim";

pub(super) struct PhysicsHost {
    state: PhysicsState,
    /// 没有物理存档：新装载的区块按坐标并入全部待查项。
    legacy: bool,
    terrain_cursor: Option<u64>,
    /// 上次见到的区块内容。
    seen: BTreeMap<ChunkPos, Chunk>,
    revs: BTreeMap<[Coord; 3], u64>,
    pending_compost: Option<crate::authority::hand_use::base_farming::plan_use::PendingCompost>,
    compost_nonce: u64,
}

fn at(c: ChunkPos) -> Pos {
    [c.x, c.y, c.z]
}

impl PhysicsHost {
    pub(super) fn open(store: &mut dyn StateStore, now_ms: u64) -> Result<Self> {
        let mut host = Self {
            state: PhysicsState::at(now_ms),
            legacy: true,
            terrain_cursor: None,
            seen: BTreeMap::new(),
            revs: BTreeMap::new(),
            pending_compost: None,
            compost_nonce: 0,
        };
        if let Some(bytes) = store.read_state(PHYSICS_DOMAIN)? {
            match decode_v1(&bytes) {
                Ok(mut state) => {
                    state.skip_to(now_ms);
                    host.state = state;
                    host.legacy = false;
                }
                Err(e) => eprintln!("存档里的物理状态读不出：{e}，按旧档方式从已载入区块重建"),
            }
        }
        Ok(host)
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(PHYSICS_DOMAIN, &encode_v1(&self.state))?;
        Ok(())
    }

    pub(super) fn is_dormant(&self) -> bool {
        self.seen.is_empty() && self.pending_compost.is_none()
    }

    pub(super) fn skip_to(&mut self, now_ms: u64) {
        self.state.skip_to(now_ms);
    }

    /// 吸收自上次以来的区块装卸与外部改动。
    fn observe(&mut self, view: &Cells, revs: &BTreeMap<[Coord; 3], u64>) {
        let now = &view.terrain.chunks;
        self.observe_residency(view, revs);
        let mut changed = Vec::new();
        for (&key, &rev) in revs {
            if self.revs.get(&key) == Some(&rev) {
                continue;
            }
            self.revs.insert(key, rev);
            let pos = ChunkPos::new(key[0], key[1], key[2]);
            let (Some(old), Some(chunk)) = (self.seen.get_mut(&pos), now.get(&pos)) else {
                continue;
            };
            let origin = pos.origin();
            old.differences(chunk, |i, _, _| {
                let p = LocalPos::from_index(i);
                changed.push([
                    origin.x + Coord::from(p.x),
                    origin.y + Coord::from(p.y),
                    origin.z + Coord::from(p.z),
                ]);
            });
            old.clone_from(chunk);
        }
        if !changed.is_empty() {
            self.state.notify_changed_many(view, &changed);
        }
    }

    /// 区块装卸：卸载的丢弃待查项，新装载的按单机规则排队。
    fn observe_residency(&mut self, view: &Cells, revs: &BTreeMap<[Coord; 3], u64>) {
        let (gone, fresh) = view.terrain.residency_changes(
            &mut self.terrain_cursor,
            self.seen.keys().copied(),
            |c| self.seen.contains_key(&c),
        );
        if !gone.is_empty() {
            let chunks: Vec<Pos> = gone.iter().copied().map(at).collect();
            self.state.forget_chunks(&chunks);
            for c in gone {
                self.seen.remove(&c);
            }
        }
        if self.legacy && !fresh.is_empty() {
            let chunks: Vec<Pos> = fresh.iter().copied().map(at).collect();
            self.state.adopt_chunks(view, &chunks);
        }
        for c in fresh {
            if !self.legacy {
                self.state.notify_chunk(view, at(c));
            }
            let chunk = &view.terrain.chunks[&c];
            // 刚装载的内容就是比对的起点；多数区块不会再改，收拢着放。
            let mut chunk = chunk.clone();
            chunk.condense();
            self.seen.insert(c, chunk);
            if let Some(&rev) = revs.get(&at(c)) {
                self.revs.insert(at(c), rev);
            }
        }
    }
}

impl AuthorityState {
    /// 存档方块表上的方块规则，首次用到时建并跨维度共用，物理与爆炸共用。
    pub(in crate::authority) fn physics_blocks(&mut self) -> Result<Arc<PhysicsBlocks>> {
        if let Some(blocks) = &self.catalog.physics_blocks {
            return Ok(Arc::clone(blocks));
        }
        let built = Arc::new(PhysicsBlocks::build(&self.catalog.block_names)?);
        Ok(Arc::clone(self.catalog.physics_blocks.insert(built)))
    }

    /// 爆炸刚写下这些空格：挨着大水体的缺口稍后灌满，见 `PhysicsState::flood_after_blast`。
    pub(in crate::authority) fn flood_crater(&mut self, air: &[(Pos, BlockId)]) -> Result<()> {
        let blocks = self.physics_blocks()?;
        let (_, terrain) = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let view = Cells {
            terrain,
            blocks: &blocks,
        };
        let removed: Vec<Pos> = air.iter().map(|&(p, _)| p).collect();
        let ceiling = mw_worldgen::terrain::SEA_LEVEL as Coord;
        self.dim
            .wildlife
            .physics
            .state
            .flood_after_blast(&view, &removed, ceiling);
        Ok(())
    }
}
