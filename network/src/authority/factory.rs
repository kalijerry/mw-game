//! 服务端的工厂线宿主：持有 `mw-factory-host` 的工厂状态与一份世界镜像，按游戏时间推进。
//!
//! 工厂规则只读 `mw_world::World`，而服务端的地形是区块快照，所以这里维护一份镜像：
//! 区块修订变了就逐格比对写入，由 `World` 自己产生方块事件，再交给 `FactoryState`。
//! 规则与单机共用 `mw-factory-host`，这里只做喂事件、推进与存取存档域。
//! 每个维度各有一份工厂宿主（见 `DimensionState`），日志域名额外维度带 `@维度标识`（窗口命令的日志域见 `factory/domain.rs`）；退回的货物排队后每刻提交一堆给掉落域（见 `factory_step`），流体只记数；
//! 物品管同步容器镜像，吸物箱直接通过两域交接写入权威容器；底座箱子每刻经缓存与物品管同步，储罐直接共用窗口的存储。

use super::terrain::TerrainSnapshot;
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_save::StateStore;
use mw_world::{BlockPos, ChunkPos, World};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
pub(super) mod magic_victory;
mod star_forges;
pub(super) mod victory;

pub(super) struct FactoryHost {
    state: FactoryState,
    mirror: World,
    terrain_cursor: Option<u64>,
    seen: BTreeMap<ChunkPos, u64>,
    containers: Containers,
    last_ms: u64,
    /// 工厂域修订：每次有写入的窗口操作加一，跨重启稳定（存档域 `authority-factory-rev`）。
    rev: u64,
    /// 等着落成掉落物的货物（方块坐标、物品键、件数），每刻最多提交一堆。
    pending: VecDeque<([Coord; 3], String, u32)>,
    /// 载具上没处放的货物：口袋坐标、物品编号、件数。每次用完就取走，不存档。
    adrift: Vec<(BlockPos, u32, u32)>,
    /// 队首本次开服内无法落地的条目数。
    return_skip: usize,
    /// 没法落成掉落物的流体条目数，仅供诊断。
    pub(super) lost_fluids: u64,
    /// 等着宿主取走的洒出液体（有界队列）。
    spilled_fluids: VecDeque<SpilledFluid>,
    /// 谁最近在看哪台机器（搬迁器不搬别人正看着的）。只在内存里。
    viewers: mover::Viewers,
    /// 开服时从存档读到的含工厂方块的区块，开服后先登记为常驻（见 `chunks.rs`）。
    resume: Vec<ChunkPos>,
    /// 物品管借用服务端箱子的同步记录。
    sync_chests: mw_factory_host::ChestSync,
    /// 服务端箱子的变化读到哪了。
    chests_seen: mw_mod_containers::Seen,
    /// 拍预演快照时带给浏览器的装配信息。
    origin: rehearsal::Origin,
    vault: Option<vault::ServerVault>,
    /// 控制器接着的熔炉。
    furnaces: furnaces::Furnaces,
    changes: Vec<torn::Change>,
    /// 本刻正在播放、禁止库网导入端口抽盘的唱片机坐标。
    playing_jukeboxes: BTreeSet<[Coord; 3]>,
}

impl FactoryHost {
    /// 工厂状态，搬载具上停放的内容时用。
    pub(super) fn state_mut(&mut self) -> &mut FactoryState {
        &mut self.state
    }

    /// 这里是否登记了工厂机器。
    pub(super) fn is_machine(&self, at: BlockPos) -> bool {
        self.state.industry.is_machine(at)
    }

    /// 产量读数，见 [`FactoryState::machine_outputs`]。
    pub(super) fn machine_outputs(
        &self,
        after: Option<BlockPos>,
        limit: usize,
    ) -> Vec<mw_factory_host::MachineOutput> {
        self.state.machine_outputs(after, limit)
    }

    pub(super) fn plant_shipments(&self) -> Vec<mw_factory_host::PlantShipment> {
        self.state.plant_shipments()
    }

    pub(super) fn structure_tally(&self) -> Vec<(BlockPos, Option<String>)> {
        self.state.structure_tally()
    }

    /// 同步地形、喂事件，退回的货物排队；不推进游戏时间。重放工厂记录前用它，
    /// 让机器先按当前世界登记，也不会在重放中途提交掉落。
    pub(super) fn sync_world(&mut self, snap: &TerrainSnapshot, revs: &BTreeMap<[Coord; 3], u64>) {
        self.sync(snap, revs);
        let events = self.mirror.drain_events();
        self.note_changes(&events);
        self.vault_events(&events);
        // 服务端同单机一样，箱子由宿主提供，液管直连窗口和存档使用的储罐。
        let dropped =
            self.state
                .on_events_with_chests(&self.mirror, &events, &events, &mut self.containers);
        self.queue_returns(&dropped);
    }

    /// 同 [`Self::sync_world`]，改线时退回箱子的货写回服务端。返回是否改过服务端箱子。
    pub(super) fn sync_world_with(
        &mut self,
        snap: &TerrainSnapshot,
        revs: &BTreeMap<[Coord; 3], u64>,
        server: &mut mw_mod_containers::Containers,
    ) -> bool {
        self.lend_chests(server, |host| host.sync_world(snap, revs))
            .1
    }

    /// 没处放的货物排队等着落地；在载具上的地面接不住，另记一份（见 `aboard.rs`）。
    fn queue_returns(&mut self, dropped: &[mw_factory_host::Dropped]) {
        for d in dropped {
            self.record_spilled_fluids(d.pos, &d.fluids);
            for &(id, count) in &d.items {
                self.queue_return(d.pos, id, count);
            }
        }
    }

    fn queue_return(&mut self, pos: BlockPos, id: u32, count: u32) {
        let items = self.state.industry.items();
        if (id as usize) >= items.len() || count == 0 {
            return;
        }
        if mw_fleet::pocketed(pos).is_some() {
            self.adrift.push((pos, id, count));
            return;
        }
        let key = items.get(mw_items::ItemId(id)).key.clone();
        self.pending.push_back(([pos.x, pos.y, pos.z], key, count));
    }

    /// 设备部件该换的外观（位置，方块编号），由服务端写进地形；每刻按镜像重算，没写成下一刻再来。
    pub(super) fn take_looks(&mut self) -> Vec<(BlockPos, mw_world::BlockId)> {
        self.state.take_block_edits(&self.mirror)
    }

    /// 下一步控制器可能动到的熔炉，调用方先把它们补算到当前时刻。
    pub(super) fn furnaces_to_catch_up(&mut self) -> Vec<[Coord; 3]> {
        self.furnaces.begin()
    }
}

mod aboard;
pub(super) mod card;
pub(super) mod chest_source;
mod chunks;
mod clock;
mod docks;
mod domain;
mod furnaces;
pub(super) mod layout_card;
mod life_collector;
pub(super) mod link;
pub(super) mod mover;
mod open;
mod plant_pages;
mod power_pages;
mod radio_pages;
mod rehearsal;
mod replayed_returns;
mod rules;
mod sites;
mod spilled;
mod torn;
mod vacuum;
pub(super) mod vault;
pub(super) mod wand;
pub(super) use domain::{current_rev, redo};
pub(in crate::authority) use spilled::take_all_spilled_fluids;
pub use spilled::SpilledFluid;
#[cfg(test)]
mod cargo_codec_tests;
#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod cutter_tests;
#[cfg(test)]
mod domain_tests;
#[cfg(test)]
mod exec_tests;
#[cfg(test)]
mod expedition_tests;
#[cfg(test)]
mod label_tests;
#[cfg(test)]
mod late_chunk_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod locked_tank_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod mover_tests;
#[cfg(test)]
mod parked_dim_tests;
#[cfg(test)]
mod pipe_tests;
#[cfg(test)]
mod plant_page_tests;
#[cfg(test)]
mod plant_run_tests;
#[cfg(test)]
mod replay_chest_tests;
#[cfg(test)]
mod replay_clock_tests;
#[cfg(test)]
mod replay_conveyor_tests;
#[cfg(test)]
mod replay_equivalence_tests;
#[cfg(test)]
mod replay_feeder_tests;
#[cfg(test)]
mod replay_node_tests;
#[cfg(test)]
mod replay_tree_tests;
#[cfg(test)]
mod scan_tests;
#[cfg(test)]
mod site_tests;
#[cfg(test)]
mod specimen_tests;
#[cfg(test)]
mod station_page_all_tests;
#[cfg(test)]
mod station_page_tests;
#[cfg(test)]
mod tank_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod vacuum_move_tests;
#[cfg(test)]
mod vacuum_tests;
#[cfg(test)]
mod vacuum_use_tests;
#[cfg(test)]
mod valve_tests;
#[cfg(test)]
mod wand_tests;
