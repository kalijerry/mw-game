//! 实时权威服务独占模拟线程的状态定义与启动装配。

pub(super) use self::dim_slot::{qualify, split_qualified, Built};
pub(crate) use self::dim_slot::{DimHandle, Pubs};
pub(super) use self::refresh::refresh_publications;
pub(super) use super::dispatch::{handle_request, SimRequest};
use super::grants::AuthorityGrants;
use super::terrain::{TerrainModule, TERRAIN_ID};
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_mod_drops::DROPS_ID;
use mw_session::PlayerId;
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) struct AuthorityState {
    /// 当前换入运行维度的全部独有状态；平时为主维度，进入额外维度时整块交换。
    pub(super) dim: dim_slot::DimensionState,
    pub(super) players: super::players::Players,
    pub(super) grants: AuthorityGrants,
    pub(super) presence: super::presence::Players,
    pub(super) packs: shared::PackHost,
    pub(super) debug: shared::Observability,
    pub(super) life: shared::PlayerLife,
    pub(super) storage: shared::Persistence,
    pub(super) online: shared::Sessions,
    pub(super) server: shared::ServerWorld,
    pub(super) tools: shared::Interactions,
    pub(super) catalog: shared::Catalog,
    pub(super) motion: shared::Motion,
    pub(super) route: shared::Dimensions,
    pub(super) story: shared::Progression,
}

impl AuthorityState {
    pub(super) fn far_loader(&self) -> Option<Arc<super::service::loader::Loader>> {
        self.route.loaders.get(&self.route.cur_dim).cloned()
    }

    pub(super) fn far_sources(&self) -> (Pubs, Arc<mw_world::NameTable>) {
        (self.publications.clone(), self.catalog.blocks.clone())
    }

    /// 区域模式下让主维度的加载队列共用这份生成器和按列缓存的水色。
    pub(super) fn main_loader(&self) -> Option<Arc<super::service::loader::Loader>> {
        self.route
            .loaders
            .get(&mw_worldgen::dimension::DimensionId::main())
            .cloned()
    }
}

mod beams;
mod build;
mod build_post;
mod deposit_extractor;
mod dim_build;
mod dim_new;
mod dim_slot;
mod dwell;
mod evict;
mod gravity;
mod mount;
mod refresh;
mod residency;
mod shared;
mod sim_range;
pub(super) mod warp_pearl;
pub(super) use build::build_state;
pub(in crate::authority) use dim_slot::DimensionState;
pub(super) use mount::Mount;
mod bonus_chest;

#[cfg(test)]
mod dwell_tests;
#[cfg(test)]
mod evict_tests;
#[cfg(test)]
mod gravity_tests;
#[cfg(test)]
mod mount_tests;
#[cfg(test)]
mod residency_fast_tests;
#[cfg(test)]
mod residency_lru_tests;
#[cfg(test)]
mod residency_tests;
#[cfg(test)]
mod sim_range_tests;
#[cfg(test)]
mod sim_range_ticket_tests;
#[cfg(test)]
mod test_state;
