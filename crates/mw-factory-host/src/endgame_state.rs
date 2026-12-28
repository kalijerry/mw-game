//! 终局设备站点（收集器、储能塔、解析炉）的装配与读写档。

use crate::domains::{
    load_domain, BULK_DRILL, CATALYST_FORGE, ENDGAME_SITE, PRESS_LINE, RESOLVER, RIGS, STAR_FORGE,
    VAULT_TOWER,
};
use crate::industry::Industry;
use crate::FactoryState;
use mw_mod_endgame_site::{
    CatalystIds, CatalystSite, EndgameView, Node, ResolverIds, ResolverSite, StarForgeIds,
    StarForgeSite,
};
use mw_save::StateStore;
use mw_world::{BlockPos, Registry};

/// 解析出宿主编号，把解析炉客户端装进工厂。
pub(crate) fn install_resolvers(industry: &mut Industry, registry: &Registry) -> ResolverSite {
    let ids = ResolverIds::resolve(
        |k| industry.items().id(k).map(|i| i.0),
        |k| industry.shop.fluid_id(k),
    );
    ResolverSite::install(&mut industry.shop.factory, registry, ids)
}

/// 解析出宿主编号，把催化熔炉客户端装进工厂。
pub(crate) fn install_catalyst_forges(
    industry: &mut Industry,
    registry: &Registry,
) -> CatalystSite {
    let ids = CatalystIds::resolve(
        |k| industry.items().id(k).map(|i| i.0),
        |k| industry.shop.fluid_id(k),
    );
    CatalystSite::install(&mut industry.shop.factory, registry, ids)
}

/// 解析出宿主编号，把恒星熔炉客户端装进工厂。
pub(crate) fn install_star_forges(industry: &mut Industry, registry: &Registry) -> StarForgeSite {
    let ids = StarForgeIds::resolve(
        |k| industry.items().id(k).map(|i| i.0),
        |k| industry.shop.fluid_id(k),
    );
    StarForgeSite::install(&mut industry.shop.factory, registry, ids)
}

impl FactoryState {
    /// `p` 处成形的储能塔或解析炉的读数。
    pub fn endgame_view(&self, p: BlockPos) -> Option<EndgameView> {
        let f = &self.industry.shop.factory;
        self.vault_towers
            .reading(f, p)
            .map(EndgameView::Tower)
            .or_else(|| self.resolvers.reading(f, p).map(EndgameView::Resolver))
            .or_else(|| self.catalyst_forges.reading(p).map(EndgameView::Catalyst))
            .or_else(|| self.warp_gates.reading(p).map(EndgameView::WarpGate))
            .or_else(|| self.gravity.reading(p).map(EndgameView::Gravity))
    }

    /// 没有配方的机器为什么闲着：熔炉的口（29）由控制器取放料，其余是还没放料（1）。
    pub(crate) fn bare_reason(&self, pos: BlockPos) -> u8 {
        if self.catalyst_forges.is_hatch(pos) {
            29
        } else if self.rail_view(pos).is_some() || self.haul_view(pos).is_some() {
            crate::machine_window::STATION_IDLE
        } else {
            1
        }
    }

    /// 读回终局设备的各个域；读不出的跳过并打日志。
    pub(crate) fn load_endgame(&mut self, store: &mut dyn StateStore) {
        load_domain(store, ENDGAME_SITE, "终局设备状态", |b| {
            self.endgame.load(b)
        });
        load_domain(store, VAULT_TOWER, "储能塔状态", |b| {
            self.vault_towers.load(b)
        });
        load_domain(store, RESOLVER, "解析炉状态", |b| {
            self.resolvers.load(b)
        });
        load_domain(store, CATALYST_FORGE, "催化熔炉状态", |b| {
            self.catalyst_forges.load(b)
        });
        load_domain(store, BULK_DRILL, "批量钻机状态", |b| {
            self.drills.load(b)
        });
        load_domain(store, PRESS_LINE, "压板线状态", |b| {
            self.press_lines.load(b)
        });
        self.press_lines.relink(&mut self.industry.shop.factory);
        self.load_extraction(store);
        load_domain(store, RIGS, "组件机器状态", |b| {
            self.rigs.load(&mut self.industry.shop.factory, b)
        });
        load_domain(store, STAR_FORGE, "恒星熔炉状态", |b| {
            self.star_forges.load(b)
        });
        self.load_gravity(store);
        self.load_warp_gate(store);
        self.load_radio(store);
    }

    /// 写出终局设备的各个域，失败的记进 `failed`。
    pub(crate) fn save_endgame(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        let factory = &self.industry.shop.factory;
        for (domain, bytes) in [
            (ENDGAME_SITE, self.endgame.save(factory)),
            (VAULT_TOWER, self.vault_towers.save(factory)),
            (RESOLVER, self.resolvers.save()),
            (CATALYST_FORGE, self.catalyst_forges.save()),
            (BULK_DRILL, self.drills.save(factory)),
            (STAR_FORGE, self.star_forges.save()),
            (PRESS_LINE, self.press_lines.save()),
            (RIGS, self.rigs.save()),
        ] {
            if let Err(e) = store.write_state(domain, &bytes) {
                failed.push(format!("{domain}：{e}"));
            }
        }
        self.save_gravity(store, failed);
        self.save_extraction(store, failed);
        self.save_hot_line(store, failed);
        self.save_quantum(store, failed);
        self.save_dense_works(store, failed);
        self.save_warp_gate(store, failed);
        self.save_radio(store, failed);
    }
}
/// 终局页面按钮键的前缀；后面接节点键。
const NODE: &str = "catalyst_node_";

fn node(key: &str) -> Option<Node> {
    let (_, name) = key.strip_prefix(NODE)?.split_once(':')?;
    Node::ALL.into_iter().find(|n| n.key() == name)
}

impl FactoryState {
    /// 终局设备页面上的按钮；不是这类按钮或那里按不了时返回假。
    pub fn press_endgame(&mut self, p: BlockPos, key: &str) -> bool {
        node(key).is_some_and(|n| self.catalyst_forges.toggle_node(p, n))
            || self.press_gravity(p, key)
            || self.press_hot_line(p, key)
            || self.press_quantum(p, key)
            || self.press_dense_works(p, key)
            || self.press_works(p, key)
            || self.press_radio(p, key)
            || self.press_contract(p, key)
            || self.press_park(p, key)
            || self.press_control_room(p, key)
    }

    /// 那里有没有这个按钮：终局设备或站点。
    pub(crate) fn site_pressable(&self, p: BlockPos, key: &str) -> bool {
        if let Some(n) = node(key) {
            return self
                .catalyst_forges
                .reading(p)
                .is_some_and(|r| r.can_toggle(n));
        }
        if let Some(op) = crate::process::bench_op(key) {
            return self.plant.site.can_operate(p, op);
        }
        self.gravity_pressable(p, key)
            || self.hot_line_pressable(p, key)
            || self.quantum_pressable(p, key)
            || self.dense_works_pressable(p, key)
            || self.works_pressable(p, key)
            || self.radio_pressable(p, key)
            || self.contract_pressable(p, key)
            || self.park_pressable(p, key)
            || self.control_room_pressable(p, key)
            || self.sites.as_ref().is_some_and(|s| s.pressable(p, key))
    }

    /// 按下 `p` 处页面上的按钮。窗口和进程内布景都走这里。
    pub fn press_site(&mut self, p: BlockPos, key: &str) -> Result<(), String> {
        if let Some(op) = crate::process::bench_op(key) {
            let done = self.plant.site.operate(p, op);
            return done.then_some(()).ok_or_else(|| "现在做不了这一步".into());
        }
        if self.press_endgame(p, key) {
            return Ok(());
        }
        let sites = self.sites.as_mut().ok_or("工厂线没有装配站点")?;
        sites.press(p, key)
    }
}
