//! 机器与电力方块的轻量快照与按页直编：后台存档在模拟线程只拷贝紧凑状态，
//! 编码、分桶、摘要和分页比对放到写盘线程做，输出字节与旧写法完全一致。

mod encode;

use crate::batches::Batches;
use crate::factory::Factory;
use crate::persist::MACHINES_DOMAIN;
use crate::persist_power::POWER_DOMAIN;
use crate::recipe::{FluidId, Recipe};
use crate::state::{MachineState, SlotState};
use crate::turn::Turn;
use encode::encode_raw;
use mw_save::paged::{write_paged, PageLedger};
use mw_save::paged_entries::page_of;
use mw_save::{SaveError, StateStore, Writer};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::Arc;

const POWER_VERSION: u8 = 1;

/// 0 或 1 槽位内联存放，常规固态机器快照零堆分配。
#[derive(Clone, Debug)]
pub(crate) enum RawSlots {
    Empty,
    One(SlotState),
    Many(Vec<SlotState>),
}

impl RawSlots {
    pub(crate) fn from_vec(mut v: Vec<SlotState>) -> Self {
        match v.len() {
            0 => Self::Empty,
            1 => Self::One(v.pop().expect("len == 1")),
            _ => Self::Many(v),
        }
    }

    fn as_slice(&self) -> &[SlotState] {
        match self {
            Self::Empty => &[],
            Self::One(s) => std::slice::from_ref(s),
            Self::Many(v) => v,
        }
    }
}

/// 紧凑机器快照：保留 `Arc<Recipe>` 与内联 `Batches::Simple`，免去克隆配方与逐项堆分配。
#[derive(Clone, Debug)]
pub(crate) struct RawMachine {
    pub(crate) input: RawSlots,
    pub(crate) output: RawSlots,
    pub(crate) order: Option<(Arc<Recipe>, u64, usize)>,
    pub(crate) choice: Option<u32>,
    pub(crate) faces: u16,
    pub(crate) batches: Batches,
    pub(crate) next_seq: u64,
    pub(crate) energy_used: u64,
    pub(crate) warm_ms: u64,
    pub(crate) warm_odd: bool,
    pub(crate) valve_open: bool,
    pub(crate) residue: Option<u32>,
    pub(crate) crowded: bool,
    pub(crate) unsteady: bool,
    pub(crate) tanks_in: Vec<Option<(FluidId, u32)>>,
    pub(crate) tanks_out: Vec<Option<(FluidId, u32)>>,
    pub(crate) reserved_out: Vec<u32>,
    pub(crate) turn: Turn,
}

impl RawMachine {
    fn from_state(s: MachineState) -> Self {
        Self {
            input: RawSlots::from_vec(s.input),
            output: RawSlots::from_vec(s.output),
            order: s.order.map(|o| (Arc::new(o.recipe), o.remaining, o.mode)),
            choice: s.choice,
            faces: s.faces,
            batches: Batches::General(s.batches),
            next_seq: s.next_seq,
            energy_used: s.energy_used,
            warm_ms: s.warm_ms,
            warm_odd: s.warm_odd,
            valve_open: s.valve_open,
            residue: s.residue,
            crowded: s.crowded,
            unsteady: s.unsteady,
            tanks_in: s.tanks_in,
            tanks_out: s.tanks_out,
            reserved_out: s.reserved_out,
            turn: s.turn,
        }
    }
}

/// 某时刻全部机器（含停放）的紧凑快照，脱离模拟状态后可安全交给后台线程编码。
pub struct MachinesSnapshot {
    names: Arc<[String]>,
    entries: Vec<(BlockPos, RawMachine)>,
}

/// 某时刻全部发电/储能方块（含停放）的电量快照。
pub struct PowerSnapshot {
    entries: Vec<(BlockPos, u64)>,
}

impl MachinesSnapshot {
    /// 在模拟线程采集此刻全部机器快照；`names` 共享只读物品键表，不逐项复制字符串。
    pub fn capture(factory: &Factory, names: Arc<[String]>) -> Self {
        let live = factory.machines.at.len();
        let parked = factory.machines.parked().size_hint().0;
        let mut entries = Vec::with_capacity(live + parked);
        for (&pos, &id) in &factory.machines.at {
            entries.push((pos, factory.plant.raw_machine_state(id)));
        }
        for (&pos, state) in factory.machines.parked() {
            entries.push((pos, RawMachine::from_state(state.clone())));
        }
        Self { names, entries }
    }

    pub(crate) fn write(
        self,
        store: &mut dyn StateStore,
        ledger: &mut PageLedger,
    ) -> Result<(), SaveError> {
        let names = self.names;
        let mut scratch = Vec::with_capacity(256);
        write_direct(store, MACHINES_DOMAIN, self.entries, ledger, |w, m| {
            scratch.clear();
            encode_raw(&mut scratch, m, &names);
            w.bytes(&scratch);
        })
    }
}

impl PowerSnapshot {
    /// 在模拟线程采集此刻全部燃料与蓄电量快照。
    pub fn capture(factory: &Factory) -> Self {
        let mut entries = factory.power.energy_levels(factory.plant.grid());
        entries.extend(factory.power.parked().map(|(&p, &e)| (p, e)));
        Self { entries }
    }

    pub(crate) fn write(
        self,
        store: &mut dyn StateStore,
        ledger: &mut PageLedger,
    ) -> Result<(), SaveError> {
        write_direct(store, POWER_DOMAIN, self.entries, ledger, |w, &energy| {
            let mut rec = [0u8; 9];
            rec[0] = POWER_VERSION;
            rec[1..].copy_from_slice(&energy.to_le_bytes());
            w.bytes(&rec);
        })
    }
}

fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn write_direct<T>(
    store: &mut dyn StateStore,
    domain: &str,
    mut entries: Vec<(BlockPos, T)>,
    ledger: &mut PageLedger,
    mut put: impl FnMut(&mut Writer, &T),
) -> Result<(), SaveError> {
    if !store.immutable_generations() {
        entries.sort_unstable_by_key(|(p, _)| (p.x, p.y, p.z));
        let mut w = Writer::new();
        w.u32(entries.len() as u32);
        for (pos, item) in &entries {
            w.pos(*pos);
            put(&mut w, item);
        }
        return store.write_state(domain, &w.finish());
    }
    let mut buckets: BTreeMap<u64, Vec<(BlockPos, T)>> = BTreeMap::new();
    for entry in entries {
        buckets.entry(page_of(entry.0)).or_default().push(entry);
    }
    let mut pages = BTreeMap::new();
    for (key, mut list) in buckets {
        list.sort_unstable_by_key(|(p, _)| (p.x, p.y, p.z));
        let mut w = Writer::new();
        w.u32(list.len() as u32);
        for (pos, item) in &list {
            w.pos(*pos);
            put(&mut w, item);
        }
        pages.insert(key, w.finish());
    }
    let revs: Vec<(u64, u64)> = pages.iter().map(|(k, b)| (*k, digest(b))).collect();
    let opened = store.begin_group();
    let written = write_paged(store, domain, &[], &revs, ledger, &mut |key| {
        pages.remove(&key).expect("只为列出的页取一次内容")
    });
    let ended = store.end_group(opened, written.is_ok());
    written.map(|_| ()).and(ended)
}

#[cfg(test)]
mod tests;
