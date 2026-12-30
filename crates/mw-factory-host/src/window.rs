//! 窗口操作：工厂域的只读视图与差量应用。
//!
//! [`FactoryView`] 回答 `mw-mod-factory` 的核对（机器还能收多少、输出口有多少、油箱还能加多少），
//! [`FactoryState::apply_stage`] 把已核对的差量原样落到机器与发电机上，单机与服务端共用。

use crate::FactoryState;
use mw_mod_factory::{parse_switch, parse_valve, FactoryRead, FactoryStage, Kind};
use mw_world::{BlockPos, Coord};
mod apply_stage;
mod compartment_setting;

fn at(pos: [Coord; 3]) -> BlockPos {
    BlockPos::new(pos[0], pos[1], pos[2])
}

/// 物品名在工厂物品表里的编号；带 `base:` 前缀的名字按去前缀处理，与单机命令一致。
fn item_id(state: &FactoryState, item: &str) -> Option<u32> {
    let key = item.strip_prefix("base:").unwrap_or(item);
    state.industry.items().id(key).map(|id| id.0)
}

/// 工厂的只读视图：宿主传入当前工厂域修订。
pub struct FactoryView<'a> {
    state: &'a FactoryState,
    rev: u64,
}

impl<'a> FactoryView<'a> {
    /// 以工厂状态和域修订构造视图。
    pub fn new(state: &'a FactoryState, rev: u64) -> Self {
        Self { state, rev }
    }
}

impl FactoryRead for FactoryView<'_> {
    fn frequency_chest(&self, id: u32) -> bool {
        self.state.frequencies.is_chest(mw_world::BlockId(id))
    }

    fn frequency(&self, v: mw_mod_factory::frequency::Visit<'_>) -> Option<u8> {
        self.state.frequencies.check(v, self.state.industry.items())
    }

    fn rev(&self) -> u64 {
        self.rev
    }

    fn offers(&self, pos: [Coord; 3], recipe: Option<u32>) -> bool {
        let shop = &self.state.industry.shop;
        let pos = at(pos);
        shop.is_machine(pos)
            && recipe.is_none_or(|id| shop.recipes_at(pos).iter().any(|r| r.id == id))
    }

    fn usable(&self, pos: [Coord; 3]) -> bool {
        let s = &self.state;
        s.camera_at(at(pos)).is_some() || s.monitor_at(at(pos)) || s.industry.usable(at(pos))
    }

    fn route_desk(&self, pos: [Coord; 3]) -> bool {
        self.state.industry.pipes().accepts_orders(at(pos))
    }

    fn disk_program(&self, pos: [Coord; 3], source: Option<&[u8]>) -> Option<Vec<u8>> {
        self.state.industry.disk_program(at(pos), source)
    }

    fn machine_block(&self, pos: [Coord; 3]) -> Option<u32> {
        let block = self
            .state
            .industry
            .read_machine(at(pos), |m| m.recipe_block());
        Some(block.flatten()?.0)
    }

    fn specimen(&self, pos: [Coord; 3], female: Option<bool>) -> Option<(String, Vec<u8>)> {
        self.state.sites.as_ref()?.specimen(at(pos), female)
    }

    fn configurable(&self, pos: [Coord; 3], spec: &str) -> bool {
        if let Some(op) = spec.strip_prefix(mw_mod_factory::SPECIMEN_LOG) {
            let sites = self.state.sites.as_ref();
            return sites.is_some_and(|s| s.specimen_ready(at(pos), op));
        }
        if let Some(fine) = crate::label_spec::pipe_spec(spec) {
            return fine && self.state.is_conduit(at(pos));
        }
        if let Some(key) = spec.strip_prefix(crate::SITE_SPEC) {
            return self.state.site_pressable(at(pos), key);
        }
        if parse_switch(spec).is_some() {
            return self.state.plant.site.switch(at(pos)).is_some();
        }
        if let Some(fits) = self.state.order_fits(at(pos), spec) {
            return fits;
        }
        if let Some(value) = parse_valve(spec) {
            let factory = &self.state.industry.shop.factory;
            return crate::valve::fits(&self.state.powerplants, factory, at(pos), value);
        }
        if mw_mod_factory::parse_charge(spec).is_some() {
            return self.state.storage.charges_from_any(at(pos)).is_some();
        }
        if mw_mod_camera::parse_spec(spec).is_some() {
            return self.state.camera_configurable(at(pos), spec);
        }
        self.state.industry.configurable(at(pos), spec)
    }

    fn check_configuration(
        &self,
        pos: [Coord; 3],
        spec: &str,
    ) -> Result<(), mw_runtime::action::Reject> {
        use mw_runtime::action::Reject;
        if spec.starts_with(mw_mod_factory::compartment_spec::PREFIX) {
            return self.state.check_compartment_config(at(pos), spec);
        }
        self.configurable(pos, spec)
            .then_some(())
            .ok_or(Reject::Missing)
    }

    fn module_change(
        &self,
        pos: [Coord; 3],
        kind: Kind,
        spec: &str,
    ) -> Option<(Vec<String>, Vec<String>)> {
        self.state.industry.module_change(at(pos), kind, spec)
    }

    fn cover_at(&self, pos: [Coord; 3], face: u8) -> Option<String> {
        self.state.industry.cover_item_at(at(pos), face)
    }

    fn room(&self, kind: Kind, pos: [Coord; 3], item: &str) -> Option<u32> {
        if matches!(
            kind,
            Kind::Choose | Kind::Use | Kind::Configure | Kind::Upgrade | Kind::Haul
        ) {
            return None; // 选配方不看库存，由 `offers` 判断
        }
        let id = item_id(self.state, item)?;
        let ind = &self.state.industry;
        if kind == Kind::Insert {
            let key = item.strip_prefix("base:").unwrap_or(item);
            let sites = self.state.sites.as_ref();
            if let Some(n) = sites.and_then(|s| s.room_for(at(pos), key)) {
                return Some(n);
            }
        }
        if kind == Kind::Take {
            let sites = self.state.sites.as_ref();
            if let Some(n) = sites.and_then(|s| s.tray_count(at(pos), id)) {
                return Some(n);
            }
        }
        match kind {
            Kind::Insert => ind.read_machine(at(pos), |m| m.input.space(id)),
            Kind::Take => ind.read_machine(at(pos), |m| m.output.count(id)),
            Kind::Withdraw => ind.read_machine(at(pos), |m| m.input.count(id)),
            Kind::Choose | Kind::Use | Kind::Configure | Kind::Upgrade | Kind::Haul => None,
            Kind::Fuel => {
                let gen = ind.generator_status(at(pos))?;
                let each = gen.fuel_items.iter().find(|(i, _)| *i == id)?.1;
                if gen.free || each == 0 {
                    return None;
                }
                let room = gen.fuel_cap.saturating_sub(gen.fuel) / each;
                Some(u32::try_from(room).unwrap_or(u32::MAX))
            }
        }
    }
}
