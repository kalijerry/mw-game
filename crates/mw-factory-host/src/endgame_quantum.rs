//! 量子机在工厂宿主的装配、事件、冷却、按钮与存读档。规则归 `mw-quantum`，站点归 `mw-mod-quantum`。

use crate::domains::{load_domain, QUANTUM};
use crate::industry::Industry;
use crate::FactoryState;
use mw_mod_quantum::{Distance, Machine, QuantumIds, QuantumReading, QuantumSite, Task};
use mw_save::StateStore;
use mw_world::{BlockPos, Registry, World, WorldEvent};

/// 选算哪类题的按钮键前缀，后面接序号；页面在 `mw-packs` 里生成。
const TASK: &str = "quantum_task:";
/// 选纠错距离的按钮键前缀，后面接序号。
const DISTANCE: &str = "quantum_distance:";

/// 解析出宿主编号，把量子机客户端装进工厂。
pub(crate) fn install(industry: &mut Industry, registry: &Registry) -> QuantumSite {
    let ids = QuantumIds::resolve(|k| industry.items().id(k).map(|i| i.0));
    QuantumSite::install(&mut industry.shop.factory, registry, ids)
}

fn choice<T: Copy>(key: &str, prefix: &str, all: &[T]) -> Option<T> {
    let n: usize = key.strip_prefix(prefix)?.parse().ok()?;
    all.get(n).copied()
}

impl FactoryState {
    pub(crate) fn apply_quantum(&mut self, world: &World, events: &[WorldEvent]) {
        let factory = &mut self.industry.shop.factory;
        self.quantum.apply(factory, world, events);
        self.quantum.relink(factory);
        self.cool_quantum();
    }

    /// 把冷量管网分给控制柜的那份告诉它们。
    pub(crate) fn cool_quantum(&mut self) {
        let cold = &self.cold;
        self.quantum
            .set_cooling(|p| cold.reading(p).map_or(0, |r| u64::from(r.permille)));
    }

    /// `p` 处控制柜的读数。
    pub fn quantum_view(&self, p: BlockPos) -> Option<QuantumReading> {
        self.quantum.reading(p, self.industry.now_ms())
    }

    /// 这个维度的胶囊航线眼下是不是算好了。
    pub fn routed(&self) -> bool {
        self.quantum.routed(self.industry.now_ms())
    }

    /// 这个维度的全厂排产眼下是不是算好了。
    pub fn scheduled(&self) -> bool {
        self.quantum.scheduled(self.industry.now_ms())
    }

    /// 按下控制柜页面上的按钮；不是这类按钮或没有变化时返回假。
    pub(crate) fn press_quantum(&mut self, p: BlockPos, key: &str) -> bool {
        if let Some(task) = choice(key, TASK, &Task::ALL) {
            return self.quantum.set_task(p, task);
        }
        choice(key, DISTANCE, &Distance::ALL).is_some_and(|d| self.quantum.set_distance(p, d))
    }

    pub(crate) fn quantum_pressable(&self, p: BlockPos, key: &str) -> bool {
        let Some(QuantumReading { rig, runner, .. }) = self.quantum_view(p) else {
            return false;
        };
        if let Some(task) = choice(key, TASK, &Task::ALL) {
            return runner.clone().set_task(rig.machine, task);
        }
        let distance = choice(key, DISTANCE, &Distance::ALL);
        rig.machine == Machine::General && distance.is_some_and(|d| d != runner.distance)
    }

    pub(crate) fn load_quantum(&mut self, store: &mut dyn StateStore) {
        load_domain(store, QUANTUM, "量子机状态", |b| self.quantum.load(b));
    }

    pub(crate) fn save_quantum(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let bytes = self.quantum.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(QUANTUM, &bytes) {
            failed.push(format!("{QUANTUM}：{e}"));
        }
    }
}
