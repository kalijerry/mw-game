//! 引力压机在工厂宿主的装配、事件、按钮与存读档。

use crate::domains::{load_domain, GRAVITY_PRESS};
use crate::industry::Industry;
use crate::FactoryState;
use mw_mod_endgame_site::{Grade, GravityIds, GravitySite, Phase};
use mw_save::StateStore;
use mw_world::{BlockPos, Registry, World, WorldEvent};

/// 选等级的按钮键前缀，后面接等级号；页面在 `mw-packs` 里生成。
const GRADE: &str = "gravity_grade:";
/// 停机复位的按钮键。
const RESET: &str = "gravity_reset";

/// 解析出宿主编号，把引力压机客户端装进工厂。
pub(crate) fn install(industry: &mut Industry, registry: &Registry) -> GravitySite {
    let ids = GravityIds::resolve(|k| industry.items().id(k).map(|i| i.0));
    GravitySite::install(&mut industry.shop.factory, registry, ids)
}

fn grade(key: &str) -> Option<Grade> {
    Grade::from_number(key.strip_prefix(GRADE)?.parse().ok()?)
}

impl FactoryState {
    pub(crate) fn apply_gravity(&mut self, world: &World, events: &[WorldEvent]) {
        let factory = &mut self.industry.shop.factory;
        self.gravity.apply(factory, world, events);
        self.gravity.relink(factory);
    }

    /// 按下压机页面上的按钮；不是这类按钮或没有变化时返回假。
    pub(crate) fn press_gravity(&mut self, p: BlockPos, key: &str) -> bool {
        match grade(key) {
            Some(g) => self.gravity.set_grade(p, g),
            None => key == RESET && self.gravity.reset(p),
        }
    }

    pub(crate) fn gravity_pressable(&self, p: BlockPos, key: &str) -> bool {
        let Some(r) = self.gravity.reading(p) else {
            return false;
        };
        match grade(key) {
            Some(g) => r.press.grade != g,
            None => key == RESET && r.press.phase == Phase::Halted,
        }
    }

    pub(crate) fn load_gravity(&mut self, store: &mut dyn StateStore) {
        load_domain(store, GRAVITY_PRESS, "引力压机状态", |b| {
            self.gravity.load(b)
        });
    }

    pub(crate) fn save_gravity(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let bytes = self.gravity.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(GRAVITY_PRESS, &bytes) {
            failed.push(format!("{GRAVITY_PRESS}：{e}"));
        }
    }
}
