//! 通用工艺结构宿主：输入蓝图编号、伸缩层数到能力的函数与工场工位种类，
//! 成形后在控制器位置启用工位并跑现有工场配方；散架时暂停并保留在制、预留与缓冲。
//! 依赖方向：`mw-world` / `mw-structure` / `mw-machine` / `mw-power` ← `mw-mod-machine`
//! ← `mw-factory-host`；口位与控制器之间按游戏时间每 100 毫秒搬运一次，每批货只归属一处。

mod compartment_tank;
mod deposit_extractor;
pub(crate) mod forming;
mod fractionation_tower;
mod particle_array;
mod refund;
mod relink;
mod save;
mod specs;
mod transfer;
mod view;

pub use deposit_extractor::DepositExtractionProgress;
pub use forming::FormingWait;
pub use specs::{sample_cap, ProcessCap, ProcessKind, ProcessSpec, PROCESS_SPECS, SAMPLE_SPEC};
pub use transfer::PROCESS_PERIOD_MS;
pub use view::{ProcessIssue, ProcessPortView, ProcessStall, ProcessView};

use crate::Workshop;
use fractionation_tower::TowerOutlets;
use mw_machine::{Dropped, Factory, Machine};
use mw_structure::{Facing, Formed, PortKind, Report};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock, Weak};
use transfer::{ProcessClient, SUPPLY_BUF_CAP};

/// 额外电网端子在 `Factory::set_extra_terminals_group` 里的组名，避免覆盖窑与冶炼炉。
pub const PROCESS_TERMINAL_GROUP: &str = "process";
/// 物品入口口默认开给每种配方原料的容量上限（件）。
pub(super) const PORT_ITEM_CAP: u32 = 64;

#[derive(Clone)]
pub(super) struct PortEntry {
    pub(super) pos: BlockPos,
    pub(super) kind: PortKind,
    pub(super) index: u8,
    pub(super) machine: Option<Weak<RwLock<Machine>>>,
}

pub(super) struct SpecMeta {
    pub(super) tower_outlets: Option<TowerOutlets>,
    pub(super) supply_item: Option<u32>,
    pub(super) accepted_inputs: Vec<u32>,
    pub(super) forming: Option<Arc<forming::Catalog>>,
}

pub(super) struct Unit {
    pub(super) tower_outlets: Option<TowerOutlets>,
    pub(super) spec_idx: usize,
    compartments: Option<compartment_tank::Compartments>,
    pub(super) ctrl_id: Option<usize>,
    pub(super) ctrl_machine: Option<Weak<RwLock<Machine>>>,
    pub(super) formed: bool,
    pub(super) ever_formed: bool,
    pub(super) facing: Facing,
    pub(super) segments: u32,
    pub(super) cap: ProcessCap,
    pub(super) ports: Vec<PortEntry>,
    pub(super) energy_port: Option<BlockPos>,
    pub(super) energy_node: Option<usize>,
    pub(super) supply_item: Option<u32>,
    pub(super) supply_per_batch: u32,
    pub(super) supply_buf: u32,
    pub(super) supply_owed: u32,
    pub(super) last_seq: u64,
    pub(super) accepted_inputs: Vec<u32>,
    pub(super) forming: Option<forming::Forming>,
    pub(super) stall: ProcessStall,
    pub(super) issues: Vec<ProcessIssue>,
    pub(super) extractor: Option<deposit_extractor::Tower>,
}

#[derive(Default)]
pub(super) struct SharedState {
    pub(super) units: BTreeMap<BlockPos, Unit>,
    fluid_keys: Vec<String>,
    pub(super) last_transfer_ms: u64,
    pub(super) dropped: Vec<Dropped>,
    pub(super) extractor_medium: Option<u32>,
}

/// 全部工艺结构控制器的运行宿主。
pub struct ProcessSite {
    specs: Vec<ProcessSpec>,
    meta: Vec<SpecMeta>,
    by_block: BTreeMap<BlockId, usize>,
    shared: Arc<RwLock<SharedState>>,
}

impl ProcessSite {
    /// 按 [`PROCESS_SPECS`] 安装到工场。精简方块表缺少某结构控制器或工位时跳过该结构。
    pub fn install(shop: &mut Workshop, blocks: &dyn BlockRegistry, specs: &[ProcessSpec]) -> Self {
        let mut kept_specs = Vec::new();
        let mut meta = Vec::new();
        let mut by_block = BTreeMap::new();
        for &spec in specs {
            let (Some(ctrl_block), Some(station_block)) = (
                blocks.lookup(spec.controller_block),
                blocks.lookup(spec.station_block),
            ) else {
                continue;
            };
            let idx = kept_specs.len();
            let supply_item = spec
                .supply_item
                .and_then(|k| shop.items().id(k).map(|i| i.0));
            let accepted_inputs = shop.station_inputs(station_block);
            by_block.insert(ctrl_block, idx);
            kept_specs.push(spec);
            meta.push(SpecMeta {
                tower_outlets: TowerOutlets::for_spec(&spec, shop),
                supply_item,
                accepted_inputs,
                forming: forming::controller(spec.controller_block)
                    .then(|| shop.forming_catalog.clone()),
            });
        }
        let shared = Arc::new(RwLock::new(SharedState {
            units: BTreeMap::new(),
            fluid_keys: compartment_tank::fluid_keys(shop, &kept_specs),
            last_transfer_ms: u64::MAX,
            dropped: Vec::new(),
            extractor_medium: shop.fluid_id(deposit_extractor::MEDIUM),
        }));
        shop.factory
            .plant
            .add_client(Box::new(ProcessClient(shared.clone())));
        Self {
            specs: kept_specs,
            meta,
            by_block,
            shared,
        }
    }

    /// 取走拆除控制器时无法放回耗材口的残留耗材。
    pub fn take_dropped(&mut self) -> Vec<Dropped> {
        let mut state = self.shared.write().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut state.dropped)
    }

    /// 处理世界事件与结构检查结果；区块流出时保留已成形结构继续运转。
    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        events: &[WorldEvent],
        formed: impl Fn(BlockPos) -> Option<Formed>,
        formed_ports: impl Fn(BlockPos) -> Option<Vec<(BlockPos, PortKind, u8)>>,
        report: impl Fn(BlockPos) -> Option<Report>,
    ) {
        let mut touched = false;
        {
            let mut state = self.shared.write().unwrap_or_else(|e| e.into_inner());
            for event in events {
                match *event {
                    WorldEvent::BlockChanged { pos, old, new } => {
                        if factory.is_look_swap(old, new) {
                            continue;
                        }
                        let (old, new) = (factory.base_block(old), factory.base_block(new));
                        if old != new
                            && (self.replaces_forming(old, new)
                                || compartment_tank::replace_unit(
                                    self,
                                    old,
                                    new,
                                    state.units.get(&pos),
                                ))
                        {
                            if let Some(removed) = state.units.remove(&pos) {
                                compartment_tank::drop_contents(pos, &removed, &mut state.dropped);
                                refund::refund_supply(pos, removed, &mut state.dropped);
                                touched = true;
                            }
                        }
                        if let Some(&spec_idx) = self.by_block.get(&new) {
                            self.insert_unit(&mut state, pos, spec_idx);
                            touched = true;
                        }
                    }
                    WorldEvent::ChunkLoaded(chunk) => {
                        self.scan_chunk(factory, world, chunk, &mut state, &mut touched);
                    }
                    WorldEvent::ChunkUnloaded(_) => {}
                }
            }
            if state.units.is_empty() && !touched {
                return;
            }
            let positions: Vec<BlockPos> = state.units.keys().copied().collect();
            for pos in positions {
                let unit = state.units.get_mut(&pos).expect("just collected");
                match formed(pos) {
                    Some(info) => {
                        unit.formed = true;
                        unit.ever_formed = true;
                        unit.facing = info.facing;
                        unit.segments = info.segments;
                        unit.cap = (self.specs[unit.spec_idx].cap)(info.segments);
                        unit.issues.clear();
                        if let Some(list) = formed_ports(pos) {
                            let old: BTreeMap<BlockPos, PortEntry> =
                                unit.ports.drain(..).map(|e| (e.pos, e)).collect();
                            unit.ports = list
                                .into_iter()
                                .map(|(p, kind, index)| {
                                    let machine = old.get(&p).and_then(|e| e.machine.clone());
                                    PortEntry {
                                        pos: p,
                                        kind,
                                        index,
                                        machine,
                                    }
                                })
                                .collect();
                        }
                        unit.energy_port = unit
                            .ports
                            .iter()
                            .find(|p| p.kind == PortKind::Power)
                            .map(|p| p.pos);
                    }
                    None => {
                        unit.formed = false;
                        unit.energy_node = None;
                        if let Some(rep) = report(pos) {
                            unit.segments = rep.segments;
                            unit.issues = rep
                                .issues
                                .iter()
                                .take(64)
                                .filter_map(|i| {
                                    Some(ProcessIssue {
                                        pos: i.pos,
                                        expected: *i.expected.first()?,
                                        found: i.found,
                                    })
                                })
                                .collect();
                        }
                    }
                }
            }
        }
        let terminals = self.extra_terminals();
        factory.set_extra_terminals_group(PROCESS_TERMINAL_GROUP, &terminals);
        self.relink(factory);
    }

    pub(super) fn insert_unit(&self, state: &mut SharedState, pos: BlockPos, spec_idx: usize) {
        let spec = &self.specs[spec_idx];
        let meta = &self.meta[spec_idx];
        state.units.entry(pos).or_insert_with(|| Unit {
            tower_outlets: meta.tower_outlets.clone(),
            spec_idx,
            compartments: compartment_tank::new(spec),
            ctrl_id: None,
            ctrl_machine: None,
            formed: false,
            ever_formed: false,
            facing: Facing::North,
            segments: 0,
            cap: (spec.cap)(0),
            ports: Vec::new(),
            energy_port: None,
            energy_node: None,
            supply_item: meta.supply_item,
            supply_per_batch: spec.supply_per_batch,
            supply_buf: 0,
            supply_owed: 0,
            last_seq: 0,
            accepted_inputs: meta.accepted_inputs.clone(),
            forming: meta.forming.clone().map(forming::Forming::new),
            stall: ProcessStall::Unformed,
            issues: Vec::new(),
            extractor: (spec.blueprint_id == deposit_extractor::SPEC.blueprint_id)
                .then(deposit_extractor::Tower::default),
        });
    }

    /// 全部已跟踪工艺结构的能量口坐标（已去重、有序）。
    pub fn extra_terminals(&self) -> Vec<BlockPos> {
        let state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let set: BTreeSet<BlockPos> = state
            .units
            .values()
            .filter(|u| u.formed)
            .filter_map(|u| u.energy_port)
            .collect();
        set.into_iter().collect()
    }
}
