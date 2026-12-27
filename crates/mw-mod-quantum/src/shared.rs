//! 全部控制柜的运行态，按游戏整秒推进。

use crate::ids::{QuantumIds, CARDS_PER_JOB};
use crate::tower::Tower;
use mw_machine::Machine as Tray;
use mw_power::Port;
use mw_quantum::{Event, Machine, Rig, Runner, Task, TAPES_PER_JOB};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{RwLock, Weak};

/// 一道路线题或排产题管多久，毫秒。
pub const EFFECT_MS: u64 = 1_800_000;
/// 连着算能攒到多久，毫秒。
pub const EFFECT_CAP_MS: u64 = 7_200_000;
/// 一道课题题给工业研究多少算力点。
pub const TOPIC_POINTS: u64 = 2_000;

/// 还没被宿主取走的进展，报给任务书；不存档。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuantumDone {
    /// 各类题算完几道，与 [`Task::ALL`] 同序。
    pub tasks: [u32; 4],
    /// 其中专用机算的。
    pub special: u32,
    /// 校准几次。
    pub calibrated: u32,
    /// 一段算完的排产题。
    pub whole: u32,
}

/// 一台控制柜。
#[derive(Default)]
pub(crate) struct Row {
    pub machine: Machine,
    pub runner: Runner,
    pub tower: Tower,
    /// 冷却水分到的千分比。
    pub cooling: u64,
    /// 出料口放不下的卡。
    pub owed: u32,
    pub tray: Option<Weak<RwLock<Tray>>>,
    pub index: Option<usize>,
    pub port: Option<Port>,
    pub grid_tier: u8,
    pub powered: bool,
}

impl Row {
    fn with<R>(&self, f: impl FnOnce(&mut Tray) -> R) -> Option<R> {
        let m = self.tray.as_ref().and_then(Weak::upgrade)?;
        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
        Some(f(&mut m))
    }

    /// 手头几盘题带；卡没搬走时当作没有，免得接着开题。
    pub fn tapes(&self, ids: &QuantumIds) -> u32 {
        match self.owed {
            0 => self.with(|m| m.input.count(ids.tape)).unwrap_or(0),
            _ => 0,
        }
    }

    pub fn rig(&self, ids: &QuantumIds) -> Rig {
        let count = |i: usize| self.with(|m| m.input.count(ids.installed[i]));
        let [pairs, odds, lines, muxed, helium] =
            std::array::from_fn(|i| u64::from(count(i).unwrap_or(0)));
        Rig {
            machine: self.machine,
            stages: self.tower.stages,
            mounts: self.tower.mounts,
            pairs,
            odds,
            lines,
            muxed,
            helium,
            cold: self.cooling,
            noisy: self.tower.noisy,
            shields: self.tower.shields,
            powered: self.powered,
        }
    }

    /// 把欠着的卡放进出料口。
    pub fn deliver(&mut self, ids: &QuantumIds) {
        if self.owed > 0 {
            let put = self.with(|m| m.output.insert(ids.card, self.owed));
            self.owed -= put.unwrap_or(0);
        }
    }
}

#[derive(Default)]
pub(crate) struct Shared {
    pub rows: BTreeMap<BlockPos, Row>,
    pub last_s: u64,
    /// 航线到什么时候有效，游戏毫秒。
    pub route_until: u64,
    /// 排产到什么时候有效，游戏毫秒。
    pub schedule_until: u64,
    /// 还没交给研究的算力点。
    pub points: u64,
    pub done: QuantumDone,
}

fn extend(until: &mut u64, now_ms: u64) {
    *until = ((*until).max(now_ms) + EFFECT_MS).min(now_ms + EFFECT_CAP_MS);
}

impl Shared {
    /// 走到 `now_ms` 为止的每个整秒；供电是上一次求解记下的。
    pub fn elapse(&mut self, now_ms: u64, ids: &QuantumIds) {
        let now_s = now_ms / 1_000;
        while self.last_s < now_s {
            let still = |r: &Row| r.runner.wait(&r.rig(ids), r.tapes(ids)).is_some();
            if self.rows.values().all(still) {
                self.last_s = now_s;
                break;
            }
            self.last_s += 1;
            let mut events = Vec::new();
            for row in self.rows.values_mut() {
                let (rig, tapes) = (row.rig(ids), row.tapes(ids));
                let Some(event) = row.runner.second(&rig, tapes) else {
                    continue;
                };
                match event {
                    Event::Started(_) => {
                        row.with(|m| m.input.extract(ids.tape, TAPES_PER_JOB));
                    }
                    Event::Done(Task::Ratio) => {
                        row.owed += CARDS_PER_JOB;
                        row.deliver(ids);
                    }
                    _ => {}
                }
                events.push((event, row.machine, row.runner.total));
            }
            for (event, machine, total) in events {
                self.count(event, machine, total);
            }
        }
    }

    fn count(&mut self, event: Event, machine: Machine, total: u64) {
        let now_ms = self.last_s * 1_000;
        let done = &mut self.done;
        match event {
            Event::Started(_) => {}
            Event::Calibrated => done.calibrated += 1,
            Event::Done(task) => {
                done.tasks[task as usize] += 1;
                done.special += u32::from(machine == Machine::Special);
                match task {
                    Task::Ratio => {}
                    Task::Route => extend(&mut self.route_until, now_ms),
                    Task::Schedule => {
                        // 拆成两段的至少要双倍时间，专用机三倍。
                        done.whole += u32::from(total < task.secs() * 2);
                        extend(&mut self.schedule_until, now_ms);
                    }
                    Task::Topic => self.points += TOPIC_POINTS,
                }
            }
        }
    }
}
