//! 工业状态的存档：机器库存与批次、发电机燃料、储能电量，按方块位置存进 `mw-save`。
//!
//! 物品按名称（`items.json` 里的键）存，换了物品表也不会错位。读档时先把状态
//! 停放在工厂里，区块流入、机器方块出现的那一刻再取走，所以读档不必等世界加载完。

use crate::industry::Industry;
use mw_mod_fluidfield::DOMAIN;
use mw_save::StateStore;
mod load_transit;

const ITEMS: &str = "pipes_items";
const FLUIDS: &str = "pipes_fluids";
const FILTERS: &str = "pipes_filters";
const LISTS: &str = "pipes_lists";
const RULES: &str = "pipes_rules";
const CONTROLLERS: &str = "controllers";
const LIMITS: &str = "pipes_limits";
const DRIVES: &str = "pipes_drives";
const TREES: &str = "pipes_trees";
const NODES: &str = "pipes_nodes";
const FLIGHTS: &str = "pipes_flights";
const ROUTES: &str = "pipes_routes";
const COVERS: &str = "pipes_covers";
const INLINE: &str = "pipes_inline";

impl Industry {
    /// 各管网保存跨区块在途包裹和速率余量，物品与流体使用工场登记名。
    pub fn save_transit(&self, store: &mut dyn StateStore) -> Result<(), String> {
        let items = self.items();
        let packets = self.pipes.save_transit(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        })?;
        let fluid = self
            .fluid_pipes
            .save_transit(|i| self.fluid_key(i).map(String::from))?;
        let filters = self.pipes.save_filters(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        let lists = self.pipes.save_lists(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        store
            .write_state(FILTERS, &filters)
            .map_err(|e| e.to_string())?;
        store
            .write_state(LISTS, &lists)
            .map_err(|e| e.to_string())?;
        store
            .write_state(CONTROLLERS, &self.controllers.save())
            .map_err(|e| e.to_string())?;
        store
            .write_state(RULES, &self.pipes.save_rules())
            .map_err(|e| e.to_string())?;
        store
            .write_state(LIMITS, &self.pipes.save_limits())
            .map_err(|e| e.to_string())?;
        store
            .write_state(DRIVES, &self.pipes.save_drives())
            .map_err(|e| e.to_string())?;
        let trees = self.pipes.save_trees(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        })?;
        store
            .write_state(TREES, &trees)
            .map_err(|e| e.to_string())?;
        store
            .write_state(NODES, &self.pipes.save_nodes())
            .map_err(|e| e.to_string())?;
        let flights = self.pipes.save_flights(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        let covers = self.covers.save(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        store
            .write_state(COVERS, &covers)
            .map_err(|e| e.to_string())?;
        let inline = self
            .inline
            .save(|i| items.get(mw_items::ItemId(i)).key.clone());
        store
            .write_state(INLINE, &inline)
            .map_err(|e| e.to_string())?;
        self.save_conveyor(store)?;
        store
            .write_state(FLIGHTS, &flights)
            .map_err(|e| e.to_string())?;
        let routes = self.pipes.save_routes(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        store
            .write_state(ROUTES, &routes)
            .map_err(|e| e.to_string())?;
        store
            .write_state(ITEMS, &packets)
            .map_err(|e| e.to_string())?;
        store.write_state(FLUIDS, &fluid).map_err(|e| e.to_string())
    }
}
