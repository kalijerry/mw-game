//! 模拟线程每刻推进牧场：吸收区块装入，把活动生物绑定到畜栏，按世界毫秒时钟结算产出、出生与散养产蛋。

use super::world::ServerPasture;
use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::writers;
use anyhow::{Context, Result};
use mw_runtime::action::ResKey;
use mw_runtime::local::Interval;
use mw_world::WorldEvent;

impl AuthorityState {
    /// 把畜牧推进到世界时钟。新装载的区块里补放野生牲畜群；散养产蛋写入掉落域。没有接线时什么都不做。
    pub(in crate::authority) fn step_husbandry(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let sim = self.sim_range();
        let day = !self.wildlife.is_night();
        let online = self.online_feet();
        let people = online
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim == self.route.cur_dim)
            .map(|(_, feet)| feet)
            .collect();
        let Some(pens) = self.dim.husbandry.as_mut() else {
            return Ok(());
        };
        let (_, snap) = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let (gone, fresh) =
            snap.residency_changes(&mut pens.terrain_cursor, pens.seen.iter().copied(), |c| {
                pens.seen.contains(&c)
            });
        for c in gone {
            pens.seen.remove(&c);
        }
        pens.seen.extend(fresh.iter().copied());
        let events: Vec<_> = fresh.into_iter().map(WorldEvent::ChunkLoaded).collect();
        let time = Interval {
            from: pens.last_ms,
            to: now.max(pens.last_ms),
        };
        let mut world = ServerPasture {
            terrain: snap,
            wildlife: &mut self.dim.wildlife,
            land: pens.land.clone(),
            pending_drops: Vec::new(),
            day,
            people,
        };
        pens.host
            .step_in(time.to, &events, time, &mut world, sim.as_ref());
        let near = pens.seen.iter().copied();
        let near = near.filter(|&c| sim.as_ref().is_none_or(|r| r.contains(c)));
        pens.host.restock(time, near, &mut world);
        let drops = world.pending_drops;
        pens.last_ms = time.to;
        self.tend_pens()?;
        for (pos, item, count) in drops {
            if let Some(idx) = table_index(self, &ResKey::plain(item)) {
                self.land_spoil_as(writers::HUSBANDRY, pos, (idx, count))?;
            }
        }
        Ok(())
    }
}
