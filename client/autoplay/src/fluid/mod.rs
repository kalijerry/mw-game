//! 做流体配方：把机器和流体管摆成一行，每台身后单独接一列电，投料、等成品，做完整行拆走。
//!
//! 拆走是为了不让罐里剩下的流体堵住下一种做法，机器也能接着用在别的线上。
//! 配方怎么连成一行见 [`chain`]，这里只管在世界里照着做。

mod chain;
mod drive;
mod layout;
mod nested;
mod place;
mod reactor;
mod rig;
mod route;
mod run;
mod spacing;
mod taps;
mod vent;
mod water;

use crate::bot::{Bot, Stuck};
use crate::know::{How, Way};
pub(crate) use chain::{runs, Catalog, Plan, Stage};
use mw_items::{FluidRecipe, ItemRegistry, StationBook};
pub(crate) use rig::Rig;
use std::collections::BTreeMap;
use vent::FLARE;

/// 一批最多做几次：再多，副产物会把没接管的罐装满。
pub(crate) const MOST_RUNS: u32 = 4;
/// 不用电、贴着水面抽水的取水机。
const SHORE_PUMP: &str = "water_pump_t0";

/// 这条配方要摆哪台机器：配方要的档位可能比工位名高。
pub(crate) fn machine_of(book: &StationBook, r: &FluidRecipe) -> String {
    book.worker(r).unwrap_or(&r.station).to_owned()
}

/// 这条做法是不是流体配方。
pub(crate) fn is_fluid_way(w: &Way) -> bool {
    matches!(&w.how, How::Machine(_, id) if id.starts_with("fluid:"))
}

/// 过滤出做法里要先拿到手的固体料；流体配方及催化熔炉的流体键由管线现送，保留原 `inputs` 供规划展示。
pub(crate) fn filter_solid_inputs(items: &ItemRegistry, w: &Way) -> Vec<(String, u32)> {
    let mut inputs = w.inputs.clone();
    if is_fluid_way(w) || crate::endgame::star_smelter::is_catalyst_forge_way(w) {
        inputs.retain(|(k, _)| items.id(k).is_some());
    }
    inputs
}

impl Bot {
    /// 做法里要先拿到手的固体料；流体由管线现送。
    pub(crate) fn solid_inputs(&self, w: &Way) -> Vec<(String, u32)> {
        filter_solid_inputs(&self.items, w)
    }

    /// 照流体配方做 `lots` 次。
    pub(crate) fn run_fluid(&mut self, w: &Way, lots: u32, depth: u32) -> Result<(), Stuck> {
        let product = self.book.product(w).ok_or("不知道这条做法出什么")?;
        let book = mw_play::station_book()?;
        let mut plan = {
            let machine = |r: &FluidRecipe| machine_of(&book, r);
            // 零档取水机要先有两桶天然水：有创造电源的场地直接用抽地下水脉的。
            let cheat = self.free(layout::FREE_SOURCE) > 0;
            let cost = |k: &str| match k {
                SHORE_PUMP if cheat => f64::INFINITY,
                // 手里现成的不用再做。
                _ if self.free(k) > 0 => 0.0,
                _ => self.book.cost(k),
            };
            let catalog = Catalog {
                fluids: book.fluids(),
                machine: &machine,
                cost: &cost,
            };
            catalog.plan(&product, &w.inputs, &self.chasing)?
        };
        // 前面几级要投的料先备齐；最后一级的料由调用方备好了。
        let counts = runs(&plan.main, lots);
        // 各条支线的次数接在一起，顺序同 `plan.sides`。
        let mut side = Vec::new();
        for branch in &plan.sides {
            let parent = branch.runs(counts[branch.join]);
            if let Some(child) = &branch.nested {
                side.extend(child.runs(parent[child.join]));
            }
            side.extend(parent);
        }
        vent::open(&mut plan, &counts, &side);
        let mut upstream: BTreeMap<String, u32> = BTreeMap::new();
        let above = plan.main.iter().zip(&counts).take(plan.main.len() - 1);
        let beside = plan.side_stages().zip(&side);
        for (stage, n) in above.chain(beside) {
            for (k, c) in &stage.items {
                *upstream.entry(k.clone()).or_default() += c * n;
            }
        }
        let upstream: Vec<_> = upstream.into_iter().collect();
        self.supply(&upstream, 1, depth)?;
        let done = self.lay_and_run(&plan, (&counts, &side), w, depth);
        for (k, n) in &upstream {
            self.release(k, *n);
        }
        done
    }
}
