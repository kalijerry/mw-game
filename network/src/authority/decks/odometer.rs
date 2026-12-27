//! 把记账接到服务端：每拍看各载具走到哪、对接口搬了多少，达到了就记任务计数。

use super::travel::CELL;
use crate::authority::quest::watch;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_fleet::pocketed;
use mw_world::{BlockPos, AIR};
use std::collections::BTreeMap;

/// 车底往下这么多格内有地面算在地上跑。
const CLEARANCE: Coord = 2;

/// 一对对接口搬运前两头各有多少：（发货口，收货口）按物品号计数。
pub(in crate::authority) type Held = Vec<[BTreeMap<u32, u32>; 2]>;

impl AuthorityState {
    /// 载具这一拍走过的路记给驾驶员。
    pub(super) fn count_travel(&mut self) -> Result<()> {
        let Some(yard) = self.decks.yard.as_ref() else {
            return Ok(());
        };
        let driven: Vec<_> = (yard.drivers.iter())
            .filter_map(|(&key, d)| {
                let pose = yard.fleet.pose(key)?;
                let at = pose.point_out([0.0; 3]);
                let driving = yard.fleet.powered(key).then_some(d.player);
                Some((key, at, driving))
            })
            .collect();
        for (key, at, driving) in driven {
            if let Some(player) = self.decks.travel.moved(key, at, driving) {
                let signal = self.medium(key)?;
                watch::signal(self, player, signal, CELL);
            }
        }
        Ok(())
    }

    /// 这辆车此刻是在水里、地上还是空中。
    fn medium(&self, key: mw_space_store::SpaceKey) -> Result<&'static str> {
        let yard = self.decks.yard.as_ref().context("fleet missing")?;
        if yard.fleet.telemetry(key).is_some_and(|t| t.draft > 0.05) {
            return Ok("vehicle:travel_water");
        }
        let (lo, hi) = yard.fleet.bounds(key).context("没有这辆载具")?;
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let pose = yard.fleet.pose(key).context("没有这辆载具")?;
        // 包围盒是载具自己的格子坐标，换到世界里找最低的那一层。
        let corners = [lo, hi];
        let low = (0..8)
            .map(|i| {
                let c = |axis: usize| f64::from(corners[i >> axis & 1][axis]);
                pose.point_out([c(0), c(1), c(2)])
            })
            .min_by(|a, b| a[1].total_cmp(&b[1]))
            .context("没有角点")?;
        let at = pose.point_out([0.0; 3]);
        let grounded = (0..=CLEARANCE).any(|down| {
            let p = BlockPos::new(
                at[0].floor() as Coord,
                low[1].floor() as Coord - down,
                at[2].floor() as Coord,
            );
            let id = terrain.chunks.get(&p.chunk()).map(|c| c.get(p.local()));
            id.is_some_and(|id| id != AIR)
        });
        Ok(if grounded {
            "vehicle:travel_land"
        } else {
            "vehicle:travel_air"
        })
    }

    /// 搬运前数一遍对上的口。
    pub(in crate::authority) fn dock_held(&self, links: &[([Coord; 3], [Coord; 3])]) -> Held {
        let count = |at| {
            let mut held = BTreeMap::new();
            let chest = self.chests.containers.get(at);
            for stack in chest.into_iter().flat_map(|c| c.slots()).flatten() {
                *held.entry(stack.item.0).or_default() += stack.count;
            }
            held
        };
        (links.iter())
            .map(|&(from, to)| [count(from), count(to)])
            .collect()
    }

    /// 搬运后按两头的增减记装车和卸货。
    pub(in crate::authority) fn count_haul(
        &mut self,
        links: &[([Coord; 3], [Coord; 3])],
        before: &Held,
    ) {
        let after = self.dock_held(links);
        for ((&(from, to), was), now) in links.iter().zip(before).zip(&after) {
            let key = |p: [Coord; 3]| pocketed(BlockPos::new(p[0], p[1], p[2])).map(|(k, _)| k);
            for (&item, &had) in &was[0] {
                let sent = had.saturating_sub(now[0].get(&item).copied().unwrap_or(0));
                let got = now[1].get(&item).copied().unwrap_or(0);
                let n = sent.min(got.saturating_sub(was[1].get(&item).copied().unwrap_or(0)));
                if n == 0 {
                    continue;
                }
                match (key(from), key(to)) {
                    (None, Some(car)) => self.decks.travel.load(car, item, n, from),
                    (Some(car), None) => {
                        if let Some((player, hauled)) = self.decks.travel.unload(car, item, n, to) {
                            watch::signal(self, player, "vehicle:hauled", hauled);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
