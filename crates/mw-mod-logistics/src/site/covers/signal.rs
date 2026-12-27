//! 信号件与开关件（同格直连）。
//!
//! 信号件每 250 毫秒读一次宿主，给出 0 至 15 的强度；同一格的开关件在强度低于阈值时停住宿主
//! 机器和同格的推送、定量、泵件，库存与批次进度原样保留。开关件那一面外接了信号电路时改听电路的，
//! 不再看同格的信号件（见 `link`）。取样放在 `refuel`：它在排电之前
//! 运行，当拍的开关结果当拍生效。强度随存档保存，读档后不必等下一拍。

use super::cfg::SignalSource;
use super::{CoverCfg, Covers, FACES};
use crate::site::containers::ChestAccess;
use crate::site::tanks::Tanks;
use mw_logistics::client::Shared;
use mw_logistics::logistics_machine_covers::{SignalReading, TICK_MS};
use mw_logistics::store::{ItemStore, Tank};
use mw_machine::{Factory, MachineProbe};
use mw_power::{Grid, LoadReq, Power, PowerClient};
use mw_world::{BlockPos, Coord, PosMap, World};
use std::collections::{BTreeMap, BTreeSet, HashMap};
mod container;
mod power_client_shared_signals;

enum Source {
    Store(Shared<dyn ItemStore>, SignalSource),
    Tank(Shared<Tank>, SignalSource),
    Machine(MachineProbe, SignalSource),
}

impl Source {
    fn read(&self) -> u8 {
        let scaled = |(value, max)| SignalReading::Scaled { value, max };
        match self {
            Source::Store(s, what) => {
                let level = s.read().unwrap_or_else(|e| e.into_inner()).fill_level();
                level.map_or(0, |l| container::strength(*what, l))
            }
            Source::Tank(t, what) => {
                let t = t.read().unwrap_or_else(|e| e.into_inner());
                container::strength(*what, (t.amount(), t.capacity()))
            }
            Source::Machine(m, SignalSource::Stock) => scaled(m.stock()).strength(),
            Source::Machine(m, SignalSource::Progress) => scaled(m.progress()).strength(),
            Source::Machine(m, SignalSource::Working) => {
                SignalReading::Flag(m.working()).strength()
            }
        }
    }
}

#[derive(Default)]
pub(super) struct SignalSet {
    sensors: BTreeMap<(BlockPos, u8), Source>,
    /// 最近一次取样的强度，也是存档内容。
    pub(super) levels: BTreeMap<(BlockPos, u8), u8>,
    /// 每格各面取最大，只记大于 0 的格。报警灯和开关按格查。
    cells: PosMap<u8>,
    /// 开关件与它要求的强度。一格有多个时全部满足才工作。
    switches: BTreeMap<(BlockPos, u8), u8>,
    /// 接了信号电路的开关件从电路读到的强度。
    pub(super) wired: HashMap<(BlockPos, u8), u8>,
    pub(super) link: super::link::Exchange,
    /// 正在取样的游戏时刻。
    pub(super) clock: u64,
    machines: BTreeMap<BlockPos, MachineProbe>,
    off: BTreeSet<BlockPos>,
    /// 强度可能变过的格与它变化前的强度，取走即清。
    changed: PosMap<u8>,
    pub(super) next_ms: u64,
}

impl SignalSet {
    pub(super) fn strength(&self, pos: BlockPos) -> u8 {
        self.cells.get(&pos).copied().unwrap_or(0)
    }

    pub(super) fn is_off(&self, pos: BlockPos) -> bool {
        self.off.contains(&pos)
    }

    pub(super) fn forget(&mut self, key: (BlockPos, u8)) {
        self.put(key, None);
    }

    /// 改一个件的取样值，记下所在格原来的强度。
    fn put(&mut self, key: (BlockPos, u8), level: Option<u8>) {
        if self.levels.get(&key).copied() == level {
            return;
        }
        let before = self.strength(key.0);
        self.changed.entry(key.0).or_insert(before);
        match level {
            Some(v) => {
                self.send(key, v);
                self.levels.insert(key, v)
            }
            None => self.levels.remove(&key),
        };
        let at = (key.0, 0)..=(key.0, u8::MAX);
        match self.levels.range(at).map(|(_, &v)| v).max() {
            Some(top) if top > 0 => self.cells.insert(key.0, top),
            _ => self.cells.remove(&key.0),
        };
    }

    /// 读档：整体换掉取样值。
    pub(super) fn replace(&mut self, levels: BTreeMap<(BlockPos, u8), u8>) {
        let old: Vec<_> = self.levels.keys().copied().collect();
        for key in old {
            self.put(key, levels.get(&key).copied());
        }
        for (key, v) in levels {
            self.put(key, Some(v));
        }
    }

    /// `out` 换成这批变化。容量由调用方留着，下一批翻转不用重新分配。
    pub(super) fn take_changes(&mut self, out: &mut Vec<([Coord; 3], u8, u8)>) {
        // 清空但留着容量，下一批翻转不用从零长起。
        let cells = &self.cells;
        out.clear();
        let changes = self
            .changed
            .drain()
            .map(|(p, old)| {
                let new = cells.get(&p).copied().unwrap_or(0);
                ([p.x, p.y, p.z], old, new)
            })
            .filter(|c| c.1 != c.2);
        out.extend(changes);
        out.sort_unstable();
    }

    /// 有东西要按拍处理。
    pub(super) fn is_active(&self) -> bool {
        !self.sensors.is_empty() || self.has_mail()
    }

    fn sample(&mut self) {
        let sensors = std::mem::take(&mut self.sensors);
        for (&key, source) in &sensors {
            self.put(key, Some(source.read()));
        }
        self.sensors = sensors;
    }

    /// 只重算一格的开关结果。
    fn apply_switch(&mut self, pos: BlockPos) {
        let at = (pos, 0)..=(pos, u8::MAX);
        let off = self
            .switches
            .range(at)
            .any(|(&k, &need)| self.is_unmet(k, need));
        if off {
            self.off.insert(pos);
        } else {
            self.off.remove(&pos);
        }
        if let Some(probe) = self.machines.get(&pos) {
            drive(probe, off);
        }
    }

    fn is_unmet(&self, key: (BlockPos, u8), need: u8) -> bool {
        let wired = self.wired.get(&key).copied();
        wired.unwrap_or_else(|| self.strength(key.0)) < need
    }

    fn apply_switches(&mut self) {
        let off: BTreeSet<BlockPos> = self
            .switches
            .iter()
            .filter(|(&key, &need)| self.is_unmet(key, need))
            .map(|(&(pos, _), _)| pos)
            .collect();
        for (pos, probe) in &self.machines {
            drive(probe, off.contains(pos));
        }
        self.off = off;
    }
}

/// 把一格开关的结果交给宿主机器。受控阀默认关着，开关件放行时要同时把它打开。
fn drive(probe: &MachineProbe, off: bool) {
    probe.set_paused(off);
    probe.set_signal_open(Some(!off));
}

pub(super) struct SharedSignals(pub(super) Shared<SignalSet>);
