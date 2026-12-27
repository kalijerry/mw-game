//! 厂房终端上的调参台：选一种有工艺窗口的设备，拧三个参数，试产，固化成卡。
//!
//! 按钮状态不入档，读档后从中间档重新调；固化下来的卡随厂房存档。

use std::collections::BTreeSet;

use mw_plant_line::inputs;
use mw_process_window::{Card, Goal, Settings, Trial, CARD_SCORE, DIAL_MAX};
use mw_world::BlockPos;

use crate::catalog::Catalog;
use crate::hall::{window_of, Hall};
use crate::site::PlantSite;

/// 一间厂房调参台上的状态。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bench {
    device: usize,
    /// 按了试产、还在等料。
    waiting: bool,
    settings: Settings,
    /// 按现在这组参数试产过的结果；拧过参数就清掉。
    trial: Option<Trial>,
}

/// 调参台上的一次操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchOp {
    /// 换下一种设备。
    Next,
    /// 第几个参数（见 `mw_process_window::AXES`）加一或减一。
    Turn {
        /// 参数下标。
        axis: usize,
        /// 加还是减。
        up: bool,
    },
    /// 用一批料试产；料还没到就排着，下一批先给试产。
    Trial,
    /// 按试产过的参数固化。
    Fix(Goal),
}

/// 调参台上要显示的内容。
#[derive(Clone, Debug)]
pub struct BenchView {
    /// 厂房里有没有工艺库；没有就固化不了卡。
    pub library: bool,
    /// 选中的这种机台有几台没接到工艺库。
    pub unlinked: usize,
    /// 当前设备的型号。
    pub model: String,
    /// 这间厂房里有窗口的设备有几种。
    pub kinds: usize,
    /// 现在拧到的参数。
    pub settings: Settings,
    /// 这组参数的试产结果。
    pub trial: Option<Trial>,
    /// 这种设备现用的卡。
    pub card: Option<Card>,
    /// 试产排着队在等料。
    pub waiting: bool,
}

/// 这间厂房里带窗口的设备种类。
fn kinds(hall: &Hall, catalog: &Catalog) -> BTreeSet<usize> {
    let windowed = |i: &usize| catalog.devices.get(*i).is_some_and(|d| d.window);
    hall.devices.values().copied().filter(windowed).collect()
}

/// 调参台现在的状态：没动过或选中的设备已经拆了，就从第一种、中间档开始。
fn current(hall: &Hall, kinds: &BTreeSet<usize>) -> Option<Bench> {
    let fresh = Bench {
        device: *kinds.first()?,
        settings: Settings([DIAL_MAX / 2; 3]),
        trial: None,
        waiting: false,
    };
    let held = hall.bench.filter(|b| kinds.contains(&b.device));
    Some(held.unwrap_or(fresh))
}

impl Hall {
    /// 排着队的试产：料齐了就扣一批、出结果。在各工位开工之前做，免得料被先领走。
    pub(crate) fn run_trial(&mut self, catalog: &Catalog) {
        let Some(bench) = self.bench.as_mut().filter(|b| b.waiting) else {
            return;
        };
        let Some(spec) = catalog.devices.get(bench.device) else {
            return;
        };
        let need: Vec<_> = inputs(&spec.recipe).collect();
        let stock = &mut self.line.ledger.stock;
        let enough = need
            .iter()
            .all(|(res, n)| stock.get(res).is_some_and(|have| have >= n));
        if !enough {
            return;
        }
        for (res, n) in need {
            if let Some(have) = stock.get_mut(&res) {
                *have -= n;
            }
        }
        bench.trial = Some(window_of(spec).trial(bench.settings));
        bench.waiting = false;
    }
}

impl PlantSite {
    fn benched(&self, terminal: BlockPos) -> Option<(Bench, BTreeSet<usize>)> {
        let hall = self.halls.get(&terminal)?;
        let kinds = kinds(hall, &self.catalog);
        Some((current(hall, &kinds)?, kinds))
    }

    /// `terminal` 这间厂房的调参台；里面没有带窗口的设备为 `None`。
    pub fn bench(&self, terminal: BlockPos) -> Option<BenchView> {
        let (bench, kinds) = self.benched(terminal)?;
        let spec = self.catalog.devices.get(bench.device)?;
        let hall = self.halls.get(&terminal)?;
        let same = hall.devices.iter().filter(|(_, &i)| i == bench.device);
        let unlinked = same.filter(|(p, _)| !hall.linked.contains(p)).count();
        Some(BenchView {
            model: spec.model.clone(),
            kinds: kinds.len(),
            settings: bench.settings,
            trial: bench.trial,
            card: self.card(terminal, bench.device),
            waiting: bench.waiting,
            library: hall.has_library(&self.catalog),
            unlinked,
        })
    }

    /// 这个操作现在做不做得成。
    pub fn can_operate(&self, terminal: BlockPos, op: BenchOp) -> bool {
        let Some((bench, kinds)) = self.benched(terminal) else {
            return false;
        };
        match op {
            BenchOp::Next => kinds.len() > 1,
            BenchOp::Turn { axis, up } => {
                let value = bench.settings.0.get(axis);
                value.is_some_and(|&v| if up { v < DIAL_MAX } else { v > 0 })
            }
            BenchOp::Trial => !bench.waiting,
            BenchOp::Fix(_) => {
                let good = bench.trial.is_some_and(|t| t.score >= CARD_SCORE);
                let hall = self.halls.get(&terminal);
                good && hall.is_some_and(|h| h.has_library(&self.catalog))
            }
        }
    }

    /// 在调参台上做一次操作；做不成返回 `false`，什么都不改。
    pub fn operate(&mut self, terminal: BlockPos, op: BenchOp) -> bool {
        if !self.can_operate(terminal, op) {
            return false;
        }
        let Some((mut bench, kinds)) = self.benched(terminal) else {
            return false;
        };
        match op {
            BenchOp::Next => {
                let later = kinds.range(bench.device + 1..).next();
                bench.device = *later.or(kinds.first()).unwrap_or(&bench.device);
                (bench.trial, bench.waiting) = (None, false);
            }
            BenchOp::Turn { axis, up } => {
                let v = &mut bench.settings.0[axis];
                *v = if up { *v + 1 } else { *v - 1 };
                (bench.trial, bench.waiting) = (None, false);
            }
            BenchOp::Trial => (bench.trial, bench.waiting) = (None, true),
            BenchOp::Fix(goal) => {
                let fixed = self.fix_card(terminal, bench.device, bench.settings, goal);
                if fixed.is_none() {
                    return false;
                }
            }
        }
        if let Some(hall) = self.halls.get_mut(&terminal) {
            hall.bench = Some(bench);
        }
        true
    }
}
