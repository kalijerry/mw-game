//! 每项建成工程的运转状态。

use std::collections::BTreeMap;

use mw_contract::{Board, Depot, Finished, Pos, Stock};
use serde::{Deserialize, Serialize};

use crate::{Service, Services};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Line {
    /// 离下一次结算已经攒了多久。
    ms: u64,
    /// 产出了、还没放进工地台出货格的货。
    made: Stock,
    /// 运到了、还没放进办事处出货格的货。
    cargo: Stock,
}

/// 全部建成工程的运转状态，随合同一起存档。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lines(BTreeMap<String, Line>);

/// 往 `desk` 的出货格放，放下的从账上划掉。
fn settle(owed: &mut Stock, desk: Pos, depot: &mut dyn Depot) {
    owed.retain(|item, n| {
        *n -= depot.give(desk, item, *n).min(*n);
        *n > 0
    });
}

fn produce(s: &Service, f: &Finished, line: &mut Line, depot: &mut dyn Depot) {
    let spec = s.lot.as_ref().and_then(|l| f.specs.get(l));
    // 当初换购顶掉了这个分项时没有记做法，按清单里排第一的算。
    let batch = spec
        .and_then(|name| s.give.get(name))
        .or_else(|| s.give.values().next());
    if let (Some(batch), true) = (batch, line.made.is_empty()) {
        line.made = batch.clone();
    }
    settle(&mut line.made, f.site, depot);
}

fn haul(s: &Service, f: &Finished, line: &mut Line, depot: &mut dyn Depot) {
    settle(&mut line.cargo, f.office, depot);
    if !line.cargo.is_empty() {
        return;
    }
    let mut room = s.freight;
    for (item, n) in depot.peek(f.site) {
        let got = depot.take(f.site, &item, n.min(room));
        room -= got.min(room);
        if got > 0 {
            *line.cargo.entry(item).or_default() += got;
        }
    }
    settle(&mut line.cargo, f.office, depot);
}

impl Lines {
    /// 按游戏时间推进。工地台没电的工程停着，不攒时间。
    pub fn advance(&mut self, services: &Services, board: &Board, ms: u64, depot: &mut dyn Depot) {
        for (id, f) in board.finished() {
            let Some(s) = services.get(id).filter(|_| board.powered(f.site)) else {
                continue;
            };
            let line = self.0.entry(id.to_owned()).or_default();
            line.ms += ms;
            while line.ms >= s.every_ms {
                line.ms -= s.every_ms;
                if !s.give.is_empty() {
                    produce(s, f, line, depot);
                }
                if s.freight > 0 {
                    haul(s, f, line, depot);
                }
            }
        }
    }

    /// 站在 `desk` 旁能乘到哪：项目名和另一端。
    pub fn ride(services: &Services, board: &Board, desk: Pos) -> Option<(String, Pos)> {
        board.finished().find_map(|(id, f)| {
            services.get(id).filter(|s| s.ride)?;
            let to = match desk {
                d if d == f.office => f.site,
                d if d == f.site => f.office,
                _ => return None,
            };
            board.powered(desk).then(|| (id.to_owned(), to))
        })
    }
}
