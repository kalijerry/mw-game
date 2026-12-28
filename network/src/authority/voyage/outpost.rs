//! 外域前哨：每秒结算各站的生保账，舱室里的人有庇护；右键控制台看账、取成品。
//!
//! 设备怎样算、舱室怎样认在 `mw_voyage::outpost`。这里只读世界和背包、提交改动。
//! 区块没载着的站停着不算账：没人的站不需要生保。货运回程捎的冰加进这里的净水账。

use super::super::voyage_freight::take;
use super::super::{handoff::Ledger, state::AuthorityState, voyage_ledger::SiteKey};
use super::{name_at, refuse, CommandReceipt, TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_items::ItemId;
use mw_journal::Handoff;
use mw_mod_containers::Chest;
use mw_mod_player::Op;
use mw_session::{Digest, OpId, PlayerId};
use mw_voyage::link;
use mw_voyage::outpost::{self, Interior, Status, Tally, CONSOLE, REACH};
use mw_world::{BlockAccess, BlockId, BlockPos};
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;

/// 读当前维度已载入的地形。
struct Loaded<'a>(&'a TerrainSnapshot);

impl BlockAccess for Loaded<'_> {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        Some(self.0.chunks.get(&p.chunk())?.get(p.local()))
    }
}

/// 控制台周围的设备和舱室。区块没载着返回 `None`；控制台没了返回 `Some(None)`。
fn survey(st: &AuthorityState, at: [Coord; 3]) -> Option<Option<(Tally, Option<Interior>)>> {
    if name_at(st, at)? != CONSOLE {
        return Some(None);
    }
    let mut tally = Tally::default();
    for dx in -REACH..=REACH {
        for dz in -REACH..=REACH {
            for dy in -1..=3 {
                let cell = [at[0] + dx, at[1] + dy, at[2] + dz];
                let Some(name) = name_at(st, cell) else {
                    continue;
                };
                let below = name_at(st, [cell[0], cell[1] - 1, cell[2]]);
                tally.add(&name, below.as_deref().unwrap_or(""));
            }
        }
    }
    let (_, terrain) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    let name = |id: BlockId| {
        let name = st.catalog.block_names.get(id.0 as usize);
        name.map_or("", String::as_str)
    };
    let room = outpost::room(&Loaded(terrain), name, at);
    Some(Some((tally, room)))
}

fn line(status: Status) -> String {
    match status {
        Status::Nominal => "生保正常".into(),
        Status::Emergency(short, secs) => format!("应急：{short:?} 不足，还能撑 {secs} 秒"),
        Status::Evacuate(short) => format!("生保失效：{short:?} 不足，请撤离"),
    }
}

impl AuthorityState {
    /// 在舱室里的玩家数。
    fn crew_in(&self, dim: &str, room: &Interior) -> u32 {
        let inside = self.story.voyage.gauges.keys().filter(|&&p| {
            let feet = self.player_feet(PlayerId(p));
            self.route.dims.current(PlayerId(p)).dim.as_str() == dim
                && feet.is_some_and(|f| {
                    let c = f.map(|v| v.floor() as Coord);
                    room.contains(BlockPos::new(c[0], c[1], c[2]))
                })
        });
        inside.count() as u32
    }

    /// 每秒一次：各前哨走一秒账。
    pub(in crate::authority) fn step_outposts(&mut self) -> Result<()> {
        let keys: Vec<SiteKey> = self.story.voyage.outposts.keys().cloned().collect();
        // 这一秒读得到控制台的站，才参加互供。
        let mut live = Vec::new();
        for key in keys {
            let dim = DimensionId::parse(&key.0).map_err(|e| anyhow!(e))?;
            if !self.route.dims.is_mounted(&dim) {
                continue;
            }
            let Ok(found) = self.in_dim(&dim, |st| survey(st, key.1)) else {
                continue;
            };
            let Some(found) = found else {
                self.story.voyage.rooms.remove(&key);
                continue;
            };
            let Some((tally, room)) = found else {
                // 控制台被拆了：账跟着没了。
                self.story.voyage.outposts.remove(&key);
                self.story.voyage.rooms.remove(&key);
                continue;
            };
            let crew = room.as_ref().map_or(0, |r| self.crew_in(&key.0, r));
            let step = tally.step(&key.0, crew);
            let Some(site) = self.story.voyage.outposts.get_mut(&key) else {
                continue;
            };
            let status = site.advance(1000, &step);
            live.push(key.clone());
            match room {
                Some(room) if !matches!(status, Status::Evacuate(_)) => {
                    self.story.voyage.rooms.insert(key, room);
                }
                _ => {
                    self.story.voyage.rooms.remove(&key);
                }
            }
        }
        self.share_outposts(&live);
        Ok(())
    }

    /// 同一外域的前哨之间匀水和氧，规则在 `mw_voyage::link`。
    fn share_outposts(&mut self, live: &[SiteKey]) {
        let mut dims: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        for (key, site) in &mut self.story.voyage.outposts {
            if live.contains(key) {
                dims.entry(key.0.as_str()).or_default().push((key.1, site));
            }
        }
        dims.values_mut().for_each(|sites| link::share(sites));
    }

    /// `dim` 有 `pods` 舱货到了家：空舱飞回去时从本土箱子里捎冰给那边的前哨。
    /// 返回捎走几块。
    pub(in crate::authority) fn resupply_outposts(
        &mut self,
        dim: &str,
        pods: u32,
        chests: &mut [([Coord; 3], Chest)],
        ice: Option<ItemId>,
    ) -> u32 {
        let Some(ice) = ice.filter(|_| pods > 0) else {
            return 0;
        };
        let held: u32 = chests.iter().map(|c| c.1.count_of(ice.0)).sum();
        let sites = self
            .story
            .voyage
            .outposts
            .iter_mut()
            .filter(|(k, _)| k.0 == dim);
        let mut sites: Vec<_> = sites.map(|(_, site)| site).collect();
        let load = held.min(pods.saturating_mul(outpost::ICE_PAYLOAD));
        let used = outpost::resupply(&mut sites, load);
        take(chests, Some(ice), used);
        used
    }

    /// `feet` 处是不是某座还撑得住的前哨舱室。
    pub(super) fn outpost_shelters(&self, dim: &str, feet: [f64; 3]) -> bool {
        let c = feet.map(|v| v.floor() as Coord);
        let at = BlockPos::new(c[0], c[1], c[2]);
        let mut rooms = self.story.voyage.rooms.iter();
        rooms.any(|(key, room)| key.0 == dim && room.contains(at))
    }
}

/// 右键控制台：登记前哨、报账、把够一件的煤和浆果干放进背包。
pub(super) fn use_console(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    pos: [Coord; 3],
) -> Result<()> {
    let (player, op, now, _) = who;
    if st.route.cur_dim.is_main() {
        return refuse(st, player, "前哨只能开在外域".into());
    }
    let key: SiteKey = (st.route.cur_dim.as_str().to_owned(), pos);
    let Some(Some((tally, room))) = survey(st, pos) else {
        return refuse(st, player, "这里的区块还没载好".into());
    };
    let old = st.story.voyage.outposts.get(&key).copied();
    let mut site = old.unwrap_or_else(outpost::fresh);
    let status = site.status(u32::from(room.is_some()));
    let (coal, dried) = outpost::harvest(&mut site);
    let food = outpost::crop(st.route.cur_dim.as_str());
    let gives = [("coal", coal), (food, dried)];
    let ops: Vec<Op> = gives
        .into_iter()
        .filter(|g| g.1 > 0)
        .map(|(item, count)| Op::Give {
            key: mw_runtime::ResKey {
                item: item.into(),
                data: Vec::new(),
            },
            count,
        })
        .collect();
    let stage = st.players.plan_all(player, ops)?;
    st.story.voyage.outposts.insert(key.clone(), site);
    let voyage = st.story.voyage.part(&st.story.voyage.stations)?;
    let mut parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    parts.push(voyage);
    let receipt = CommandReceipt {
        chunk: BlockPos::new(pos[0], pos[1], pos[2]).chunk(),
        revision: 0,
        placements: 0,
    };
    let game = (player, op, st.story.voyage.world_ms, who.3);
    let logged = st.log_parts(
        Ledger::Command,
        game,
        Handoff::None,
        parts,
        &receipt.encode(),
    );
    if let Err(e) = logged {
        match old {
            Some(old) => st.story.voyage.outposts.insert(key, old),
            None => st.story.voyage.outposts.remove(&key),
        };
        return Err(e);
    }
    st.players.commit_player(player, stage, now);
    st.story.voyage.apply(st.story.voyage.stations.clone());
    let sealed = if room.is_some() {
        "舱室气密"
    } else {
        "舱室没有围严，站里没有庇护"
    };
    let text = format!(
        "{sealed}；{}。氧 {}，水 {}，电 {}。取出煤 {coal}、{} {dried}。",
        line(status),
        site.oxygen,
        site.water,
        tally.step(st.route.cur_dim.as_str(), 0).power,
        if food == "dried_berry" {
            "浆果干"
        } else {
            "菇干"
        },
    );
    st.online.chat.tell(player, text)?;
    Ok(())
}

#[cfg(test)]
mod tests;
