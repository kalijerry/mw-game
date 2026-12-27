//! 重核热线在工厂宿主的装配、事件、按钮与存读档。规则归 `mw-decay`，站点归 `mw-mod-decay`。

use crate::domains::{load_domain, HOT_LINE};
use crate::industry::Industry;
use crate::FactoryState;
use mw_decay::{Kind, Nuclide, Run};
use mw_mod_decay::{DecaySite, HotIds, HotReading};
use mw_save::StateStore;
use mw_world::{BlockPos, Registry, World, WorldEvent};

/// 选轰击时长的按钮键前缀，后面接序号；页面在 `mw-packs` 里生成。
const RUN: &str = "hot_run:";
/// 选分离哪种核素的按钮键前缀，后面接序号。
const PICK: &str = "hot_pick:";

/// 解析出宿主编号，把热线客户端装进工厂。
pub(crate) fn install(industry: &mut Industry, registry: &Registry) -> DecaySite {
    let ids = HotIds::resolve(|k| industry.items().id(k).map(|i| i.0));
    DecaySite::install(&mut industry.shop.factory, registry, ids)
}

fn choice<T: Copy>(key: &str, prefix: &str, all: &[T]) -> Option<T> {
    let n: usize = key.strip_prefix(prefix)?.parse().ok()?;
    all.get(n).copied()
}

impl FactoryState {
    /// 束线要先处理同一批事件，靶站才知道自己收不收得到束。
    pub(crate) fn apply_hot_line(&mut self, world: &World, events: &[WorldEvent]) {
        let factory = &mut self.industry.shop.factory;
        self.hot_line.apply(factory, world, events);
        self.hot_line.relink(factory);
        self.hot_line.set_beams(&self.beams.fed());
    }

    /// `p` 处热线设备的读数。
    pub fn hot_line_view(&self, p: BlockPos) -> Option<HotReading> {
        self.hot_line.reading(p)
    }

    /// 按下热线页面上的按钮；不是这类按钮或没有变化时返回假。
    pub(crate) fn press_hot_line(&mut self, p: BlockPos, key: &str) -> bool {
        if let Some(run) = choice(key, RUN, &Run::ALL) {
            return self.hot_line.set_run(p, run);
        }
        choice(key, PICK, &Nuclide::ALL).is_some_and(|n| self.hot_line.set_pick(p, n))
    }

    pub(crate) fn hot_line_pressable(&self, p: BlockPos, key: &str) -> bool {
        let Some(HotReading { cell, .. }) = self.hot_line.reading(p) else {
            return false;
        };
        match cell.kind {
            Kind::Target => choice(key, RUN, &Run::ALL).is_some_and(|r| r != cell.run),
            Kind::Splitter => choice(key, PICK, &Nuclide::ALL).is_some_and(|n| n != cell.pick),
            Kind::Latch | Kind::Fixer => false,
        }
    }

    /// 读回热线；束线的状态要已经读回。
    pub(crate) fn load_hot_line(&mut self, store: &mut dyn StateStore) {
        load_domain(store, HOT_LINE, "重核热线状态", |b| {
            self.hot_line.load(b)
        });
        self.hot_line.set_beams(&self.beams.fed());
    }

    pub(crate) fn save_hot_line(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        if let Err(e) =
            store.write_state(HOT_LINE, &self.hot_line.save(&self.industry.shop.factory))
        {
            failed.push(format!("{HOT_LINE}：{e}"));
        }
    }
}
