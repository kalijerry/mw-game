//! 从 `pack_dispatch` 拆出：`dispatch_step_ctx`、`look_pack_block`、`flash_actor` 等。

use super::*;

impl VoxelGame {
    pub(crate) fn dispatch_step_ctx(
        &mut self,
        events: &[WorldEvent],
        time: Interval,
        sim_range: Option<&mw_world::sim_range::SimRange>,
        io: &mut PackStepIO<'_, '_>,
    ) {
        let _ = self.with_pack_ctx(
            io,
            time.to,
            sim_range,
            |pack, ctx| pack.step_ctx(ctx, events, time),
            |_| false,
        );
    }

    pub(crate) fn look_pack_block(&self, pos: BlockPos, block_id: &str) -> Vec<LookLine> {
        let state = self.dim.simulation.state();
        if state.packs.is_empty() {
            return Vec::new();
        }
        let world = self.dim.streamer.world();
        let registry = &*self.registry;
        let items = &state.base.items;
        let mut lines = Vec::new();
        for pack in &state.packs {
            lines.extend(pack.look_block(pos, block_id, world, registry, items));
        }
        lines
    }

    pub(crate) fn flash_actor(&mut self, actor_id: u64) {
        let seen = self.seen_actor(actor_id);
        self.hit_feedback(actor_id, seen);
    }

    pub(crate) fn actor_is_down(&self, actor_id: u64) -> bool {
        if self.remote_down(actor_id) {
            return true;
        }
        let now = self.dim.simulation.now_ms();
        let packs = &self.dim.simulation.state().packs;
        packs.iter().any(|pack| pack.actor_down(actor_id, now))
    }

    pub(crate) fn look_pack_actor(&self, actor_id: u64, kind_name: &str) -> Vec<LookLine> {
        let state = self.dim.simulation.state();
        if state.packs.is_empty() {
            return Vec::new();
        }
        let world = self.dim.streamer.world();
        let items = &state.base.items;
        let mut lines = Vec::new();
        for pack in &state.packs {
            lines.extend(pack.look_actor(actor_id, kind_name, world, items));
        }
        lines
    }
}

impl VoxelGame {
    /// 种植装置种下的作物格。
    pub(super) fn planted(&self) -> Vec<([Coord; 3], &'static str)> {
        #[cfg(feature = "factory")]
        if let Some(factory) = self.dim.simulation.state().factory.as_ref() {
            if let Some(sites) = factory.sites.as_ref() {
                return mw_packs::planted(sites.sim());
            }
        }
        Vec::new()
    }

    /// 仪式等划出的区域：（不刷敌怪，耕地保湿，丰收）。
    pub(super) fn rite_zones(&self) -> (Zones, Zones, Zones) {
        #[cfg(feature = "factory")]
        if let Some(factory) = self.dim.simulation.state().factory.as_ref() {
            if let Some(sites) = factory.sites.as_ref() {
                let sim = sites.sim();
                return (
                    mw_packs::quiet_zones(sim),
                    mw_packs::wet_zones(sim),
                    mw_packs::bounty_zones(sim),
                );
            }
        }
        Default::default()
    }
}
