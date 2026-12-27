//! 核心直接用料实做：只发挖的、锭和代玩做不了的原料，能用工作台、熔炉和机器做的都做出来。
//!
//! 超平坦世界里挖不到东西，叶子原料一律发；做料用的机器本身也发。每件记下实做了、
//! 只能发、还是卡在哪，打在日志里。

use crate::bot::{Bot, Stuck};
use crate::know::{How, Way};
use std::collections::{BTreeMap, BTreeSet};

/// 一件直接用料最多给多久（游戏时间，秒）。
const PATIENCE: f64 = 7200.0;
/// 做法树最多往下展几层。
const DEEPEST: u32 = 8;

/// 做一件用料要先发的东西。
#[derive(Default)]
struct Kit {
    leaves: BTreeMap<String, u32>,
    stations: BTreeSet<String>,
}

fn is_ingot(item: &str) -> bool {
    item.starts_with("ingot_") || item.ends_with("_ingot")
}

impl Bot {
    /// 代玩会做的那条做法里估价最低的；没有就是叶子原料。
    fn bench_way(&self, item: &str) -> Option<Way> {
        if is_ingot(item) {
            return None;
        }
        let ways = self.book.ways(item).iter();
        let ways = ways.filter(|w| match &w.how {
            How::Grid(_) | How::Smelt(_) => true,
            How::Machine(_, id) => !id.starts_with("fluid:"),
            _ => false,
        });
        ways.min_by(|a, b| {
            let cost = |w: &Way| self.book.way_cost(&self.items, w);
            cost(a).total_cmp(&cost(b))
        })
        .cloned()
    }

    fn plan(&mut self, item: &str, n: u32, path: &mut Vec<String>, kit: &mut Kit) {
        let way = self.bench_way(item);
        let way = way.filter(|w| {
            path.len() < DEEPEST as usize && !w.inputs.iter().any(|(k, _)| path.contains(k))
        });
        let Some(way) = way else {
            *kit.leaves.entry(item.to_owned()).or_default() += n;
            return;
        };
        if let Some(station) = way.station() {
            kit.stations.insert(station.to_owned());
        }
        let lots = n.div_ceil(way.out.max(1));
        self.pinned.insert(item.to_owned(), way.clone());
        path.push(item.to_owned());
        for (input, count) in &way.inputs {
            self.plan(input, count * lots, path, kit);
        }
        path.pop();
    }

    /// 上一件剩下的料会塞满背包：清空后把留用的（做好的核心和备好的用料）原样发回。
    fn empty_pockets(&mut self, least: usize) -> Result<(), Stuck> {
        if self.room() >= least {
            return Ok(());
        }
        let kept: Vec<(String, u32)> = self
            .kept
            .iter()
            .map(|(k, n)| (k.clone(), (*n).min(self.have(k))))
            .filter(|(_, n)| *n > 0)
            .collect();
        self.cheat("/clear".into())?;
        // 等背包同步到清空，不然紧跟着的 /give 按旧数目核对。
        self.wait(1.0);
        for (item, n) in kept {
            self.give(&item, n)?;
        }
        Ok(())
    }

    /// 备好一件核心直接用料并留用。做不出来就记下原因改为直接发。
    pub(super) fn stock_direct(&mut self, item: &str, n: u32) -> Result<(), Stuck> {
        self.empty_pockets(20)?;
        self.pinned.clear();
        let mut kit = Kit::default();
        self.plan(item, n, &mut Vec::new(), &mut kit);
        if kit.leaves.contains_key(item) {
            eprintln!("  用料 发 {item}×{n}（原料、锭或没有可做的做法）");
            self.give(item, n)?;
            self.keep(item, n);
            return Ok(());
        }
        let bench = ["workbench".to_owned(), "furnace".to_owned()];
        for station in kit.stations.iter().chain(&bench) {
            if self.placed(station).is_none() && self.have(station) == 0 {
                self.give(station, 1)?;
            }
        }
        // 高档机器要整条接电线（各档电缆、变压器、发电机），算在机器本身里一起发。
        for station in &kit.stations {
            for part in crate::power::wire_line_for(station) {
                let want = if part.starts_with("cable") { 8 } else { 1 };
                if self.free(part) < want {
                    self.give(part, want)?;
                }
            }
        }
        // 做工具、火把这些顺手活的料。超平坦世界里没有树和石头。
        for (base, count) in [("log", 64), ("cobble", 32)] {
            if self.free(base) < count {
                self.give(base, count)?;
            }
        }
        for (leaf, count) in &kit.leaves {
            // 多发一点，摆错和余料都有得补。
            self.give(leaf, count + 2)?;
        }
        if self.free("coal") < 16 {
            self.give("coal", 64)?;
        }
        self.deadline = self.diary.all.total() + PATIENCE;
        let made = self.get(item, n);
        self.deadline = f64::INFINITY;
        self.pinned.clear();
        match made {
            Ok(()) => eprintln!("  用料 实做 {item}×{n}，发了 {:?}", kit.leaves),
            Err(why) => {
                eprintln!("  用料 卡住 {item}×{n}：{why}");
                // 追到一半可能开着窗口、拿着东西：清干净再发。
                self.chasing.clear();
                self.wait(3.0);
                self.empty_pockets(usize::MAX)?;
                self.give(item, n)?;
            }
        }
        self.keep(item, n);
        Ok(())
    }
}
