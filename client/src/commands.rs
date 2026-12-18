use crate::world::{Block, Cell, World};
use mw_factory::Outlet;
use serde_json::{json, Value};

impl World {
    /// Additional device details belong to the native panel, not the replay protocol.
    pub fn panel_view(&self) -> Value {
        let mut v = self.view();
        for (key, outlet) in [("press", Outlet::Press), ("assembly", Outlet::Assembly)] {
            v[format!("{key}_auto")] = self.factory.automatic(outlet).into();
            v[format!("{key}_output_blocker")] = self.factory.output_blocker(outlet).into();
            v[format!("{key}_duration_ms")] = outlet.duration_ms().into();
        }
        v
    }

    /// Project against the same FIFO reservations and finite warehouse as a real order.
    /// This copy never replaces the authoritative line, even on confirmation.
    pub fn plan(&self, units: u32) -> Value {
        let mut line = self.factory.clone();
        if let Err(message) = line.command("order", units) {
            return json!({"error":message});
        }
        let mut view = line.view();
        view["orders"]
            .as_array_mut()
            .unwrap()
            .pop()
            .expect("accepted request")
    }

    fn outlet(&self, cell: Cell) -> Result<Outlet, String> {
        match self.blocks.get(&cell) {
            Some(Block::Press) => Ok(Outlet::Press),
            Some(Block::Assembler) => Ok(Outlet::Assembly),
            _ => Err("当前方块没有加工输出槽".into()),
        }
    }

    pub fn toggle_output(&mut self, cell: Cell) -> Result<(), String> {
        let outlet = self.outlet(cell)?;
        self.factory
            .set_automatic(outlet, !self.factory.automatic(outlet));
        Ok(())
    }

    pub fn eject_once(&mut self, cell: Cell) -> Result<(), String> {
        self.factory.eject_once(self.outlet(cell)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planning_leaves_no_reservations_and_honors_prior_requests() {
        let mut w = World::new(true);
        let start = w.save();
        assert!(w.plan(50)["error"].is_string());
        let request = w.plan(100);
        assert_eq!(request["blocked_reason"], "warehouse_full");
        assert_eq!(w.save(), start);
        w.command("order", 15_000).unwrap();
        let waiting = w.save();
        let next = w.plan(1_000);
        assert_eq!(next["shortage"], 1_000);
        assert_eq!(next["blocked_reason"], "raw_shortage");
        assert_eq!(w.save(), waiting);
        w.command("order", 1_000).unwrap();
        assert_eq!(w.view()["orders"][2], next);
    }

    #[test]
    fn manual_output_survives_save_without_mutating_topology() {
        let mut w = World::new(true);
        assert!(w.toggle_output([0, 0, 0]).is_err());
        w.toggle_output([-2, 0, 0]).unwrap();
        w.advance(20_000);
        let mut restored = World::restore(&w.save()).unwrap();
        assert_eq!(restored.links(), 31);
        assert_eq!(restored.panel_view()["press_auto"], false);
        assert_eq!(restored.view()["press_progress_ms"], 10_000);
        restored.eject_once([-2, 0, 0]).unwrap();
        assert_eq!(restored.view()["in_transit"], 100);
        assert!(restored.eject_once([-2, 0, 0]).is_err());
        restored.toggle_output([-2, 0, 0]).unwrap();
        assert_eq!(restored.panel_view()["press_auto"], true);
    }
}
