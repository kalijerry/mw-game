//! 联机的货运发射台：清点钻机、按游戏时间发货、到货进本土起航控制台旁的箱子。
//!
//! 到货后空舱飞回外域，顺路从箱子里捎冰给那边的前哨。
//! 节拍、舱容和燃料在 `mw_voyage::freight`，账在 `voyage_ledger`。全服每个维度一处站点；
//! 每次发射、到货连同箱子的改动写进同一条交接日志。

use super::handoff::Ledger;
use super::handoff_hook::Part;
use super::state::AuthorityState;
use super::voyage::{name_at, refuse};
use anyhow::{anyhow, Result};
use mw_coord::{coord, Coord};
use mw_items::{ItemId, ItemStack};
use mw_mod_containers::{Chest, ContainersStage, Write};
use mw_session::{Digest, OpId, PlayerId};
use mw_voyage::capsule::{self, Ship, SHIPS};
use mw_voyage::freight::{Ask, LINER};
use mw_voyage::station::Station;
use mw_voyage::structures::{drill_layout, port_layout, CARGO_CONSOLE, REACH};
use mw_world::BlockPos;
use mw_worldgen::dimension::DimensionId;

/// 控制台四面。
const SIDES: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];

/// 在外域右键货运控制台：清点附近钻机，开张或报告现状。
pub(super) fn open_port(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    console: [Coord; 3],
    receipt: &[u8],
) -> Result<()> {
    let player = who.0;
    let dim = st.route.cur_dim.clone();
    let Some(ship) = Ship::of_dimension(dim.as_str()).filter(|s| s.ore.is_some()) else {
        return refuse(st, player, "货运发射台要搭在能采矿的外域".into());
    };
    let at = BlockPos::new(console[0], console[1], console[2]);
    let span = [-REACH, REACH].map(|d| at.offset([d, d, d]).chunk());
    for x in span[0].x..=span[1].x {
        for y in span[0].y..=span[1].y {
            for z in span[0].z..=span[1].z {
                st.ensure_resident(mw_world::ChunkPos::new(x, y, z))?;
            }
        }
    }
    let gaps = capsule::missing(port_layout(), |offset, part| {
        is_block(st, at.offset(offset), part)
    });
    if !gaps.is_empty() {
        let count: usize = gaps.iter().map(|g| g.1).sum();
        return refuse(st, player, format!("货运发射台还差 {count} 个部件"));
    }
    let drills = count_drills(st, at, ship);
    let key = dim.as_str().to_owned();
    let mut next = st.story.voyage.stations.clone();
    let station = next.entry(key).or_default();
    if drills == 0 && station.port.is_none() {
        return refuse(st, player, "附近没有搭在露头上的钻机".into());
    }
    let now = st.story.voyage.clock();
    station.freight.set_drills(now, drills);
    station.port = Some(console);
    let f = &station.freight;
    let text = format!(
        "钻机 {} 座，发射台存 {} 份，在路上 {} 份，{} 秒后发射",
        f.drills,
        f.hold,
        f.in_transit(),
        f.next_ms.saturating_sub(now) / 1000
    );
    let part = st.story.voyage.part(&next)?;
    let game = (who.0, who.1, st.story.voyage.world_ms, who.3);
    st.log_parts(
        Ledger::Command,
        game,
        mw_journal::Handoff::None,
        vec![part],
        receipt,
    )?;
    st.story.voyage.apply(next);
    st.online.chat.tell(player, text)?;
    Ok(())
}

fn is_block(st: &AuthorityState, at: BlockPos, name: &str) -> bool {
    name_at(st, [at.x, at.y, at.z]).as_deref() == Some(name)
}

/// 控制台周围搭好的钻机数。
fn count_drills(st: &AuthorityState, at: BlockPos, ship: Ship) -> u32 {
    let Some(ore) = ship.ore else {
        return 0;
    };
    let metal = ore.strip_prefix("ore_").unwrap_or(ore);
    let outcrop = format!("base:outcrop_{metal}");
    let mut n = 0;
    for x in -REACH..=REACH {
        for y in -REACH..=REACH {
            for z in -REACH..=REACH {
                let cell = at.offset([x, y, z]);
                let drill = || drill_layout().into_iter();
                if is_block(st, cell, &outcrop)
                    && drill().all(|(o, part)| is_block(st, cell.offset(o), part))
                {
                    n += 1;
                }
            }
        }
    }
    n
}

impl AuthorityState {
    /// 每秒一次，停在主维度时调：各外域发射台发货、到货。
    pub(super) fn step_freight(&mut self) -> Result<()> {
        let world_ms = self.world.now_ms();
        self.story.voyage.world_ms = world_ms;
        let now = self.story.voyage.clock();
        let second = now / 1000;
        if std::mem::replace(&mut self.story.voyage.last_step, second) == second {
            return Ok(());
        }
        self.step_outposts()?;
        if self
            .story
            .voyage
            .stations
            .values()
            .all(|s| s.port.is_none())
        {
            return Ok(());
        }
        let mut next = self.story.voyage.stations.clone();
        let before = self.home_chests();
        let mut chests = before.clone();
        let mut landed = 0u32;
        let sites = self.story.voyage.outposts.clone();
        let mut supplied = 0u32;
        // 推进剂从本土起航控制台旁的磁阱取。
        let console = self
            .story
            .voyage
            .stations
            .get(DimensionId::main().as_str())
            .and_then(|s| s.site)
            .map(|[x, y, z]| BlockPos::new(x, y, z));
        for ship in SHIPS {
            let Some(station) = next.get_mut(ship.dimension) else {
                continue;
            };
            let Some(port) = station.port else {
                continue;
            };
            // 控制台所在区块载着、方块却没了：发射台被拆了。
            let dim = DimensionId::parse(ship.dimension).map_err(|e| anyhow!(e))?;
            let name = self.in_dim(&dim, |st| name_at(st, port));
            if name.ok().flatten().is_some_and(|n| n != CARGO_CONSOLE) {
                station.port = None;
                station.freight = Default::default();
                continue;
            }
            let items = self.chests.items().clone();
            let factory = &mut self.factory;
            station.freight.load(now, ship.segments, |ask| match ask {
                Ask::Fuel(need) => pay(&mut chests, capsule::FUELS.map(|k| items.id(k)), need),
                Ask::Liner => line(&mut chests, items.id(LINER)),
                Ask::Propellant => console
                    .zip(factory.as_mut())
                    .is_some_and(|(at, host)| host.take_freight_propellant(at)),
            });
            if let Some(ore) = ship.ore.and_then(|o| items.id(o)) {
                let flying = station.freight.pods.len();
                landed += station
                    .freight
                    .deliver(now, |cargo| store(&mut chests, ore, cargo));
                let home = (flying - station.freight.pods.len()) as u32;
                supplied +=
                    self.resupply_outposts(ship.dimension, home, &mut chests, items.id("ice"));
            }
        }
        let mut stage = ContainersStage::default();
        for ((pos, old), (_, new)) in before.iter().zip(&chests) {
            if old.slots() != new.slots() {
                let image = new.slots().iter();
                let image = image.map(|s| s.map(|s| (new.key_of(&s), s.count)));
                stage.put(*pos, Write::Image(image.collect()));
            }
        }
        // 只是产量往前走了：能从上一份账重算出来，不写日志。
        let moved = |a: &Station, b: &Station| {
            a.port != b.port
                || a.freight.next_ms != b.freight.next_ms
                || a.freight.pods != b.freight.pods
        };
        let durable = next.iter().any(|(k, s)| {
            self.story
                .voyage
                .stations
                .get(k)
                .is_none_or(|old| moved(old, s))
        });
        let chest_part = self.chest_part(&stage);
        if !durable && chest_part.is_none() {
            self.story.voyage.stations = next;
            return Ok(());
        }
        let mut parts: Vec<Part> = chest_part.into_iter().collect();
        parts.push(self.story.voyage.part(&next)?);
        let writer = PlayerId(super::writers::VOYAGE);
        let who = (writer, OpId(self.story.voyage.rev + 1), world_ms, Digest(0));
        let logged = self.log_parts(Ledger::Server, who, mw_journal::Handoff::None, parts, &[]);
        if let Err(e) = logged {
            self.story.voyage.outposts = sites;
            return Err(e);
        }
        self.chests.commit(stage, world_ms);
        self.story.voyage.apply(next);
        if landed > 0 {
            super::quest::watch::signal_online(self, "voyage:cargo_landed", landed);
        }
        if supplied > 0 {
            super::quest::watch::signal_online(self, "voyage:ice_supplied", supplied);
        }
        Ok(())
    }

    /// 本土起航控制台四面的箱子（熔炉不算），拷出来改。
    fn home_chests(&self) -> Vec<([Coord; 3], Chest)> {
        let home = self.story.voyage.stations.get(DimensionId::main().as_str());
        let Some([x, y, z]) = home.and_then(|s| s.site) else {
            return Vec::new();
        };
        SIDES
            .iter()
            .filter_map(|[dx, dy, dz]| {
                let pos = [x + coord(*dx), y + coord(*dy), z + coord(*dz)];
                let chest = self.chests.lookup(pos).0?;
                (!chest.is_furnace()).then(|| (pos, chest.clone()))
            })
            .collect()
    }
}

fn pay(chests: &mut [([Coord; 3], Chest)], fuels: [Option<ItemId>; 5], need: u64) -> bool {
    let count =
        |item: Option<ItemId>| item.map_or(0, |i| chests.iter().map(|c| c.1.count_of(i.0)).sum());
    let Some(bill) = capsule::pay(need, fuels.map(count)) else {
        return false;
    };
    for (item, n) in fuels.into_iter().zip(bill) {
        take(chests, item, n);
    }
    true
}

/// 箱子里有内衬就用掉一件。
fn line(chests: &mut [([Coord; 3], Chest)], liner: Option<ItemId>) -> bool {
    let held = |i: ItemId| chests.iter().any(|c| c.1.count_of(i.0) > 0);
    let found = liner.is_some_and(held);
    if found {
        take(chests, liner, 1);
    }
    found
}

pub(super) fn take(chests: &mut [([Coord; 3], Chest)], item: Option<ItemId>, mut n: u32) {
    let Some(item) = item else {
        return;
    };
    for (_, chest) in chests {
        for i in 0..chest.slots().len() {
            let Some(s) = chest.slots()[i].filter(|s| s.item == item && n > 0) else {
                continue;
            };
            let used = s.count.min(n);
            n -= used;
            chest.set_slot(i, Some(s.with_count(s.count - used)));
        }
    }
}

/// 整舱放得下才放。
fn store(chests: &mut [([Coord; 3], Chest)], item: ItemId, mut cargo: u32) -> bool {
    let room: u32 = chests.iter().map(|c| c.1.space_for(item.0)).sum();
    if room < cargo {
        return false;
    }
    for (_, chest) in chests {
        cargo -= chest.give(ItemStack::new(item, cargo));
    }
    true
}
