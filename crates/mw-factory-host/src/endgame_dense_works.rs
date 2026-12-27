//! 分级压机和约束烧结炉在工厂宿主的装配、事件、冷却、按钮与存读档。
//! 规则归 `mw-endgame::dense_works`，站点归 `mw-mod-dense`。

use crate::domains::{load_domain, DENSE_WORKS};
use crate::industry::Industry;
use crate::FactoryState;
use mw_mod_dense::{Aim, DenseIds, DenseSite, PressSet, MATERIALS};
use mw_save::StateStore;
use mw_world::{BlockPos, Registry, World, WorldEvent};
use std::collections::BTreeMap;

/// 选压哪种料的按钮键前缀，后面接序号；页面在 `mw-packs` 里生成。
const MATERIAL: &str = "dense_material:";
/// 选取向的按钮键前缀，后面接序号。
const AIM: &str = "dense_aim:";

/// 解析出宿主编号，把两种设备的客户端装进工厂。
pub(crate) fn install(industry: &mut Industry, registry: &Registry) -> DenseSite {
    let ids = DenseIds::resolve(|k| industry.items().id(k).map(|i| i.0));
    DenseSite::install(&mut industry.shop.factory, registry, ids)
}

/// 按下 `key` 以后的压机设置；不是压机的按钮时没有。
fn next_set(set: PressSet, key: &str) -> Option<PressSet> {
    use mw_mod_dense::Pace::{Fast, Slow};
    let mut next = set;
    match key {
        "dense_powder" => next.ordinary = !set.ordinary,
        "dense_pace" => next.pace = if set.pace == Slow { Fast } else { Slow },
        "dense_relief" => next.skip_relief = !set.skip_relief,
        _ => {
            next.material = key.strip_prefix(MATERIAL)?.parse().ok()?;
            if usize::from(next.material) >= MATERIALS.len() {
                return None;
            }
        }
    }
    Some(next)
}

fn next_aim(key: &str) -> Option<Aim> {
    let n: usize = key.strip_prefix(AIM)?.parse().ok()?;
    Aim::ALL.get(n).copied()
}

impl FactoryState {
    pub(crate) fn apply_dense_works(&mut self, world: &World, events: &[WorldEvent]) {
        let factory = &mut self.industry.shop.factory;
        self.dense_works.apply(factory, world, events);
        self.dense_works.relink(factory);
        self.cool_dense_works();
    }

    /// 把冷却水分到多少、旁边的超导磁体够不够冷告诉它们。
    pub(crate) fn cool_dense_works(&mut self) {
        let devices = self.dense_works.devices();
        let cryo = self.cold.cryo(&devices);
        let field: BTreeMap<BlockPos, bool> = devices.into_iter().zip(cryo).collect();
        let cold = &self.cold;
        self.dense_works.set_cooling(|p| {
            let water = cold.reading(p).map_or(0, |r| u64::from(r.permille));
            (water, field.get(&p).copied().unwrap_or(false))
        });
    }

    /// 按下两种设备页面上的按钮；不是这类按钮或没有变化时返回假。
    pub(crate) fn press_dense_works(&mut self, p: BlockPos, key: &str) -> bool {
        if let Some(aim) = next_aim(key) {
            return self.dense_works.set_aim(p, aim);
        }
        let set = self.dense_works.reading(p).and_then(|r| r.work.ok());
        let next = set.and_then(|r| next_set(r.set, key));
        next.is_some_and(|next| self.dense_works.set_press(p, next))
    }

    pub(crate) fn dense_works_pressable(&self, p: BlockPos, key: &str) -> bool {
        match self.dense_works.reading(p).map(|r| r.work) {
            Some(Ok(press)) => next_set(press.set, key).is_some_and(|next| next != press.set),
            Some(Err(furnace)) => next_aim(key).is_some_and(|aim| aim != furnace.aim),
            None => false,
        }
    }

    pub(crate) fn load_dense_works(&mut self, store: &mut dyn StateStore) {
        load_domain(store, DENSE_WORKS, "致密核设备状态", |b| {
            self.dense_works.load(b)
        });
    }

    pub(crate) fn save_dense_works(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let bytes = self.dense_works.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(DENSE_WORKS, &bytes) {
            failed.push(format!("{DENSE_WORKS}：{e}"));
        }
    }
}
