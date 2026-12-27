//! 一个世界里全部合同的现状，和按游戏时间推进。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub(crate) use crate::progress::{add, Check, Office, SiteDesk};
pub(crate) use crate::progress::{Progress, Stage};
use crate::{Book, TICK_MS};

/// 整数坐标。
pub type Pos = [i64; 3];
/// 物品键到件数。
pub type Stock = BTreeMap<String, u64>;

/// 办事处和工地台的进出货口：宿主接到管道能碰到的库存上。
pub trait Depot {
    /// `desk` 进货格里现在有什么。
    fn peek(&mut self, desk: Pos) -> Stock;
    /// 从进货格取走至多 `n` 件，返回取到的件数。
    fn take(&mut self, desk: Pos, item: &str, n: u64) -> u64;
    /// 往出货格放，返回放下的件数。
    fn give(&mut self, desk: Pos, item: &str, n: u64) -> u64;
}

/// 一个世界里的全部合同。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub(crate) offices: Vec<(Pos, Office)>,
    pub(crate) sites: Vec<(Pos, SiteDesk)>,
    pub(crate) active: BTreeMap<String, Progress>,
    /// 建成的区域项目。
    #[serde(default)]
    pub(crate) finished: BTreeMap<String, crate::Finished>,
    /// 办完过几次。
    pub(crate) done: BTreeMap<String, u64>,
    /// 还没长出来的方块。
    pub(crate) builds: Vec<(Pos, String)>,
    #[serde(skip)]
    pub(crate) milestones: Vec<String>,
    pub(crate) rest: u64,
}

impl Board {
    pub(crate) fn office(&self, at: Pos) -> Option<&Office> {
        self.offices.iter().find(|o| o.0 == at).map(|o| &o.1)
    }

    pub(crate) fn office_mut(&mut self, at: Pos) -> Option<&mut Office> {
        self.offices
            .iter_mut()
            .find(|o| o.0 == at)
            .map(|o| &mut o.1)
    }

    pub(crate) fn site_mut(&mut self, at: Pos) -> Option<&mut SiteDesk> {
        self.sites.iter_mut().find(|o| o.0 == at).map(|o| &mut o.1)
    }

    /// 登记一个办事处；已经有的不动。
    pub fn open_office(&mut self, at: Pos) {
        if self.office(at).is_none() {
            self.offices.push((at, Office::default()));
            self.offices.sort_by_key(|o| o.0);
        }
    }

    /// 撤掉办事处，返回它手上的货。合同进度留着，等下一个办事处接手。
    pub fn close_office(&mut self, at: Pos) -> Stock {
        let Some(i) = self.offices.iter().position(|o| o.0 == at) else {
            return Stock::new();
        };
        let mut out = self.offices.remove(i).1.owed;
        for progress in self.active.values_mut() {
            if progress.office == Some(at) {
                progress.office = None;
                for lot in progress.lots.values_mut() {
                    for (item, n) in lot.drain() {
                        add(&mut out, &item, n);
                    }
                    lot.sample = Check::None;
                }
            }
        }
        out
    }

    /// 登记一座工地台，`turn` 是朝向。
    pub fn open_site(&mut self, at: Pos, turn: u8, water: bool) {
        match self.site_mut(at) {
            Some(site) => (site.turn, site.water) = (turn, water),
            None => {
                let site = SiteDesk {
                    turn,
                    water,
                    ..SiteDesk::default()
                };
                self.sites.push((at, site));
                self.sites.sort_by_key(|o| o.0);
            }
        }
    }

    /// 撤掉工地台，返回它手上的货。收下的成套箱退出来，已经长出的实物不动。
    pub fn close_site(&mut self, book: &Book, at: Pos) -> Stock {
        let Some(i) = self.sites.iter().position(|o| o.0 == at) else {
            return Stock::new();
        };
        let mut out = self.sites.remove(i).1.owed;
        for (id, progress) in &mut self.active {
            if progress.site.is_some_and(|s| s.0 == at) {
                progress.site = None;
                let rule = book.get(id).and_then(|c| c.site.as_ref());
                if let Some(rule) = rule {
                    add(&mut out, &rule.crate_item, progress.received);
                }
                progress.received = 0;
            }
        }
        out
    }

    /// 办事处有没有大件运出通道。
    pub fn set_exit(&mut self, at: Pos, clear: bool) {
        if let Some(office) = self.office_mut(at) {
            office.exit = clear;
        }
    }

    /// 办事处旁有几座检测台。
    pub fn set_benches(&mut self, at: Pos, n: u8) {
        if let Some(office) = self.office_mut(at) {
            office.benches = n.min(crate::MAX_BENCHES);
        }
    }

    /// 告诉办事处或工地台这一段有没有电；没电时什么都不动。
    pub fn set_power(&mut self, at: Pos, on: bool) {
        if let Some(office) = self.office_mut(at) {
            office.powered = on;
        }
        if let Some(site) = self.site_mut(at) {
            site.powered = on;
        }
    }

    /// 全部办事处和它们的检测台数。
    pub fn offices(&self) -> impl Iterator<Item = (Pos, u8)> + '_ {
        self.offices.iter().map(|(at, o)| (*at, o.benches))
    }

    /// 全部工地台。
    pub fn sites(&self) -> impl Iterator<Item = Pos> + '_ {
        self.sites.iter().map(|s| s.0)
    }

    /// 某张合同办完过几次。
    pub fn done(&self, id: &str) -> u64 {
        self.done.get(id).copied().unwrap_or(0)
    }

    /// 等着长出来的方块。
    pub fn builds(&self) -> &[(Pos, String)] {
        &self.builds
    }

    /// 宿主放好了（或那格被别的东西占着放弃了）这些格子。
    pub fn built(&mut self, cells: &[Pos]) {
        self.builds.retain(|(p, _)| !cells.contains(p));
    }

    /// 取走上次以来的进展，供任务书计数。
    pub fn take_milestones(&mut self) -> Vec<String> {
        std::mem::take(&mut self.milestones)
    }

    /// 按游戏时间推进。
    pub fn advance(&mut self, book: &Book, ms: u64, depot: &mut dyn Depot) {
        let total = self.rest + ms;
        self.rest = total % TICK_MS;
        let ticks = total / TICK_MS;
        if ticks == 0 {
            return;
        }
        // 收货和结款一次做完；检测按刻走。
        self.receive(book, depot);
        for _ in 0..ticks {
            self.inspect(book);
        }
        self.ship(book, depot);
        self.settle(depot);
    }

    fn settle(&mut self, depot: &mut dyn Depot) {
        let offices = self.offices.iter_mut().map(|(at, o)| (*at, &mut o.owed));
        let sites = self.sites.iter_mut().map(|(at, s)| (*at, &mut s.owed));
        for (at, owed) in offices.chain(sites) {
            owed.retain(|item, n| {
                *n -= depot.give(at, item, *n);
                *n > 0
            });
        }
    }
}
