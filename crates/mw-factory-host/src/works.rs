//! 全厂统筹在工厂运行态里的接线：事件、用电、按钮、存档，以及把厂房名册配上厂务口。
//!
//! 台子每秒的推进要动库网，由 `mw-vault-host` 拿着 [`FactoryState::works_mut`] 走；这里不认识库网。

use std::collections::BTreeSet;

use mw_machine::{Dropped, Factory};
use mw_mod_plant::{PortKind, Process};
use mw_save::StateStore;
use mw_works::{Block, DepotView, DeskView, Floor, Step, Works};
use mw_world::{BlockPos, BlockRegistry, Face, World, WorldEvent};

use crate::camera_power::CameraLoads;
use crate::domains::{load_domain, WORKS};
use crate::FactoryState;

/// 用电登记的序号从这里起，与探头、站点、港口、仓库和发射场错开。
const SEQ_BASE: u32 = 1 << 24;
/// 下单按钮的键前缀，后面接物品键。
const PLACE: &str = "works:";
const QTY: &str = "works_qty";
const PAGE: &str = "works_page";
const CANCEL: &str = "works_cancel";
const RESERVE: &str = "works_reserve";
const CHANNEL: &str = "works_channel";

/// 一个世界里的统筹设备连同它们的用电登记。
pub(crate) struct WorksSite {
    site: Works,
    loads: CameraLoads,
}

impl WorksSite {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            site: Works::new(blocks),
            loads: CameraLoads::skipping(SEQ_BASE),
        }
    }

    /// 喂世界事件，返回拆掉的厂务口手上的料。
    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        self.site.apply(world, events);
        let spilled = self.site.take_spilled().into_iter();
        let count = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
        spilled
            .map(|(pos, goods)| Dropped {
                pos,
                items: goods.into_iter().map(|(i, n)| (i, count(n))).collect(),
                fluids: Vec::new(),
            })
            .collect()
    }

    /// 推进前把用电申请对齐。
    pub(crate) fn sync_loads(&mut self, factory: &mut Factory) {
        self.loads.sync(factory, self.site.demands());
    }

    /// 电网结算之后收下供电结果。
    pub(crate) fn settle_power(&mut self) {
        for (pos, on) in self.loads.results() {
            self.site.set_power(pos, on);
        }
    }
}

fn step(p: Process) -> Step {
    let wide = |goods: Vec<(u32, u32)>| goods.into_iter().map(|(i, n)| (i, n.into())).collect();
    Step {
        inputs: wide(p.inputs),
        outputs: wide(p.outputs),
        fluids_in: wide(p.fluids_in),
        fluids_out: wide(p.fluids_out),
        ms: p.ms,
        units: p.units,
    }
}

impl FactoryState {
    /// 全厂统筹的状态；推进它的是库网宿主。
    pub fn works_mut(&mut self) -> &mut Works {
        &mut self.works.site
    }

    /// 装了厂务口的成形厂房，工序和口都配好。
    pub fn works_floors(&self) -> Vec<Floor> {
        let gates: BTreeSet<BlockPos> = self.works.site.all(Block::Gate).collect();
        if gates.is_empty() {
            return Vec::new();
        }
        let rolls = self.plant.site.roster().into_iter();
        rolls
            .map(|roll| {
                let beside = |kind: PortKind| -> Vec<BlockPos> {
                    let ports = roll.ports.iter().filter(|(_, k)| **k == kind);
                    let cells = ports.flat_map(|(&p, _)| Face::ALL.map(|f| p.neighbor(f)));
                    let near: BTreeSet<BlockPos> = cells.filter(|c| gates.contains(c)).collect();
                    near.into_iter().collect()
                };
                Floor {
                    terminal: roll.terminal,
                    feeds: beside(PortKind::In),
                    takes: beside(PortKind::Out),
                    steps: roll.processes.into_iter().map(step).collect(),
                    busy: roll.busy,
                    stuck: roll.stuck,
                }
            })
            .filter(|f| !f.feeds.is_empty() || !f.takes.is_empty())
            .collect()
    }

    /// 厂务口 `gate` 旁边的进料口或出料口。
    pub fn works_ports(&self, gate: BlockPos, inlet: bool) -> Vec<BlockPos> {
        let kind = if inlet { PortKind::In } else { PortKind::Out };
        let near = Face::ALL.map(|f| gate.neighbor(f));
        let port = |p: &BlockPos| self.plant.site.port_kind(*p) == Some(kind);
        near.into_iter().filter(port).collect()
    }

    /// `pos` 处统筹台的状态。
    pub fn works_desk(&self, pos: BlockPos) -> Option<DeskView> {
        self.works.site.desk_view(pos)
    }

    /// `pos` 处打包器或拆包器的状态。
    pub fn works_depot(&self, pos: BlockPos) -> Option<DepotView> {
        self.works.site.depot_view(pos)
    }

    /// `pos` 处是不是厂务口。
    pub fn is_works_gate(&self, pos: BlockPos) -> bool {
        self.works.site.block(pos) == Some(Block::Gate)
    }

    /// 按下统筹设备页面上的按钮；不是这类按钮或按不了时返回假。
    pub(crate) fn press_works(&mut self, p: BlockPos, key: &str) -> bool {
        let site = &mut self.works.site;
        match key {
            QTY => site.next_qty(p),
            PAGE => site.next_page(p),
            CANCEL => site.cancel(p),
            RESERVE => site.toggle_reserve(p),
            CHANNEL => site.next_channel(p),
            _ => {
                let item = key.strip_prefix(PLACE);
                let item = item.and_then(|k| self.industry.items().id(k));
                item.is_some_and(|i| self.works.site.place(p, i.0))
            }
        }
    }

    /// 那里有没有这个按钮。只看台子自己记着的事，不看眼下有哪些厂房：崩溃重放时厂房可能还没认出来。
    pub(crate) fn works_pressable(&self, p: BlockPos, key: &str) -> bool {
        let site = &self.works.site;
        match key {
            QTY | PAGE | RESERVE => site.block(p) == Some(Block::Desk),
            CANCEL => site.can_cancel(p),
            CHANNEL => matches!(site.block(p), Some(Block::Packer | Block::Unpacker)),
            _ => {
                let item = key.strip_prefix(PLACE);
                let known = item.is_some_and(|k| self.industry.items().id(k).is_some());
                known && site.can_place(p)
            }
        }
    }

    pub(crate) fn load_works(&mut self, store: &mut dyn StateStore) {
        let items = self.industry.items();
        let site = &mut self.works.site;
        load_domain(store, WORKS, "全厂统筹状态", |b| {
            site.load(b, &|k| items.id(k).map(|i| i.0))
        });
    }

    pub(crate) fn save_works(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let bytes = self.works.site.save(&|item| self.item_key(item));
        if let Err(e) = store.write_state(WORKS, &bytes) {
            failed.push(format!("{WORKS}：{e}"));
        }
    }
}
