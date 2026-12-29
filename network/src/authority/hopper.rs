//! 服务端的漏斗、合成器与对接口推进：规则在 `mw_mod_containers`，这里按游戏时间顺序
//! 补算邻近熔炉、吸取正上方世界掉落物、取差量、写交接日志再提交。

mod suck;

use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Context, Result};
use mw_coord::{coord, Coord};
use mw_fleet::{pocketed, Mouth, Trade};
use mw_mod_containers::crafter::CRAFTER_SLOTS;
use mw_mod_containers::dock::{dock, DOCK_SLOTS};
use mw_mod_containers::hopper::{
    craft_stage, hopper_stage_observed_with_jukeboxes, running_crafters, HopperMove,
    HOPPER_PERIOD_MS, HOPPER_SLOTS,
};
use mw_mod_containers::ContainersStage;
use mw_mod_drops::DROPS_ID;
use mw_mod_factory::FactoryStage;
use mw_runtime::action::Stage;
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 漏斗与合成器在日志里的写者编号。
const HOPPER_WRITER: u64 = crate::authority::writers::HOPPER;
/// 一刻最多补跑的周期数（一分钟）；停顿更久的部分不补。
const MAX_CATCH_UP: u64 = 60_000 / HOPPER_PERIOD_MS;

impl AuthorityState {
    /// 当前维度的漏斗和合成器推进到现在。
    pub(super) fn step_hoppers(&mut self) -> Result<()> {
        let slot = self.world.now_ms() / HOPPER_PERIOD_MS;
        let done = self.chests.sim.hopper_slot.replace(slot).unwrap_or(slot);
        let with = |n: usize| -> Vec<[Coord; 3]> {
            let all = self.chests.containers.iter();
            all.filter(|(_, c)| c.slots().len() == n)
                .map(|(p, _)| *p)
                .collect()
        };
        // (时刻, 合成器位置；搬运为空)：同一时刻先搬运后合成。
        let mut due: Vec<(u64, Option<[Coord; 3]>)> = Vec::new();
        let rises = self.circuit.rises();
        if !rises.is_empty() {
            let containers = &self.chests.containers;
            let mut crafters = with(CRAFTER_SLOTS);
            // 料齐就做的合成器不等信号。
            crafters.retain(|&p| {
                let memory = containers.get(p).and_then(|c| c.memory());
                memory.is_some_and(|m| m.pulse)
            });
            due.extend(
                rises
                    .into_iter()
                    .filter(|(_, p)| crafters.contains(p))
                    .map(|(t, p)| (t, Some(p))),
            );
        }
        let hoppers = if done < slot {
            with(HOPPER_SLOTS)
        } else {
            Vec::new()
        };
        let docks = if done < slot {
            self.dock_goods(with(DOCK_SLOTS))?
        } else {
            Vec::new()
        };
        let crafting = done < slot && running_crafters(&self.chests.containers).next().is_some();
        if !hoppers.is_empty() || !docks.is_empty() || crafting {
            let from = done.max(slot.saturating_sub(MAX_CATCH_UP));
            due.extend((from + 1..=slot).map(|k| (k * HOPPER_PERIOD_MS, None)));
        }
        if due.is_empty() {
            return Ok(());
        }
        due.sort_unstable();
        let stops: BTreeMap<_, _> = self.circuit.held_every(HOPPER_PERIOD_MS);
        for (at, crafter) in due {
            let near = crafter.map_or_else(|| hoppers.clone(), |p| vec![p]);
            for [x, y, z] in near {
                for near in [[x, y + 1, z], [x, y - 1, z], [x - 1, y, z], [x + 1, y, z]] {
                    self.chests.catch_up(near, at);
                }
                self.chests.catch_up([x, y, z - 1], at);
                self.chests.catch_up([x, y, z + 1], at);
            }
            let (mut stage, output, mut moves) =
                self.automation_stage(at, crafter, &stops, &docks)?;
            let drops_stage = if crafter.is_none() && !hoppers.is_empty() {
                let pulled: BTreeSet<[Coord; 3]> = moves
                    .iter()
                    .filter(|m| m.to == m.hopper)
                    .map(|m| m.hopper)
                    .collect();
                let suck = self.plan_hopper_drop_sucks(at, &hoppers, &pulled, &stops, &mut stage);
                moves.extend(suck.moves);
                suck.drops
            } else {
                Default::default()
            };
            let Some(part) = self.chest_part(&stage) else {
                continue;
            };
            let held = crafter.is_none().then(|| self.dock_held(&docks));
            let op = self.chests.rev() + 1;
            let who = (PlayerId(HOPPER_WRITER), OpId(op), at, Digest(0));
            let mut parts = vec![part];
            parts.extend(self.factory_part(&output));
            let drops_commit = (!Stage::is_empty(&drops_stage)).then(|| {
                let rev = self.world.revision(DROPS_ID).unwrap_or(0);
                let payload = drops_stage.encode();
                parts.push(self.world_part(DROPS_ID, (HOPPER_WRITER, op), &payload));
                (rev, payload)
            });
            let logged =
                self.log_parts(Ledger::Server, who, mw_journal::Handoff::None, parts, &[])?;
            if let Some(host) = self.factory.as_mut() {
                if let Err(error) = host.commit(&output) {
                    self.void_logged(logged, who.0, who.1, at);
                    return Err(error);
                }
            }
            if let Some((expected_revision, payload)) = drops_commit {
                if let Err(error) = self.world.submit(RawCmd {
                    target: DROPS_ID.into(),
                    player: HOPPER_WRITER,
                    op,
                    expected_revision,
                    payload,
                }) {
                    self.void_logged(logged, who.0, who.1, at);
                    return Err(anyhow!("hopper drop suck commit: {error:?}"));
                }
                if let Some(next_rev) = self.online.next_scene_rev.checked_add(1) {
                    self.online.next_scene_rev = next_rev;
                }
            }
            self.chests.commit(stage, at);
            if let Some(held) = held {
                self.count_haul(&docks, &held);
            }
            self.record_hopper_moves(at, moves);
        }
        Ok(())
    }

    /// 漏斗最近一个周期内完成搬运的画面标记；过期自动剔除，不参与存档与库存账本。
    pub(super) fn hopper_cargo_marks(&self) -> Vec<mw_factory_host::CargoMark> {
        let now = self.world.now_ms();
        self.chests
            .sim
            .hopper_moves
            .iter()
            .filter_map(|(&(hopper, from, to), &(color, moved_at))| {
                let elapsed = now.checked_sub(moved_at)?;
                (elapsed < HOPPER_PERIOD_MS).then_some(mw_factory_host::CargoMark {
                    cell: hopper,
                    from: Some(from),
                    to: Some(to),
                    permille: (elapsed * 1000 / HOPPER_PERIOD_MS) as u32,
                    rate: (1_000_000 / HOPPER_PERIOD_MS) as u32,
                    count: 1,
                    color,
                })
            })
            .collect()
    }

    fn record_hopper_moves(&mut self, at: u64, moves: Vec<HopperMove>) {
        let now = self.world.now_ms();
        let items = self.chests.items().clone();
        let sim = &mut self.chests.sim.hopper_moves;
        sim.retain(|_, &mut (_, moved_at)| moved_at <= now && now - moved_at < HOPPER_PERIOD_MS);
        if at > now || now - at >= HOPPER_PERIOD_MS {
            return;
        }
        for m in moves {
            let color = mw_factory_host::item_color(&items.get(m.item).key);
            sim.insert((m.hopper, m.from, m.to), (color, at));
        }
    }

    /// 一个时刻的差量：`crafter` 为空是全部漏斗搬运一次，否则是那台合成器做一份。
    fn automation_stage(
        &self,
        at: u64,
        crafter: Option<[Coord; 3]>,
        stops: &BTreeMap<u64, std::collections::BTreeSet<[Coord; 3]>>,
        docks: &[([Coord; 3], [Coord; 3])],
    ) -> Result<(ContainersStage, FactoryStage, Vec<HopperMove>)> {
        let names = self.block_names_near()?;
        let name = |at| names(at);
        let state = &self.chests.containers;
        let mut output = FactoryStage::default();
        let (stage, moves) = match crafter {
            None => {
                let held = |pos| stops.get(&at).is_some_and(|s| s.contains(&pos));
                let recipes = self.chests.sim.recipes();
                let playing = self.chests.jukebox.playing_cells();
                hopper_stage_observed_with_jukeboxes(
                    state,
                    name,
                    held,
                    docks,
                    recipes,
                    &playing,
                    &mut |pos, fits| {
                        self.factory
                            .as_ref()?
                            .stage_output(pos, state.items(), &mut output, fits)
                    },
                )
            }
            Some(pos) => match self.chests.sim.recipes() {
                Some(recipes) => (craft_stage(state, name, &[pos], recipes), Vec::new()),
                None => (ContainersStage::default(), Vec::new()),
            },
        };
        Ok((stage, output, moves))
    }

    /// 地上或载具上某一格的方块名；区块没加载时没有。
    pub(super) fn block_names_near<'a>(
        &'a self,
    ) -> Result<impl Fn([Coord; 3]) -> Option<&'a str> + 'a> {
        let snap = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        let names = &self.catalog.block_names;
        Ok(move |[x, y, z]: [Coord; 3]| {
            let chunk = ChunkPos::new(
                x.div_euclid(coord(CHUNK_SIZE)),
                y.div_euclid(coord(CHUNK_SIZE)),
                z.div_euclid(coord(CHUNK_SIZE)),
            );
            let local = LocalPos::new(
                x.rem_euclid(coord(CHUNK_SIZE)) as u8,
                y.rem_euclid(coord(CHUNK_SIZE)) as u8,
                z.rem_euclid(coord(CHUNK_SIZE)) as u8,
            );
            // 载具上的漏斗和箱子记在口袋坐标，地形里没有。
            let ground = snap.chunks.get(&chunk).map(|c| c.get(local));
            let id = ground.or_else(|| {
                let at = [x, y, z];
                let (_, cell) = self.decks.pocket_cell(at)?;
                Some(self.decks.pocket_space(at)?.get(cell))
            })?;
            names.get(id.0 as usize).map(String::as_str)
        })
    }

    /// 重新看一遍哪些对接口对上了，顺便记下来给司机看。
    fn dock_goods(&mut self, ports: Vec<[Coord; 3]>) -> Result<Vec<([Coord; 3], [Coord; 3])>> {
        let goods = self.docked(ports)?;
        if let Some(yard) = self.decks.yard.as_mut() {
            yard.docked.goods.clone_from(&goods);
        }
        let raw = |p: BlockPos| [p.x, p.y, p.z];
        Ok(goods.into_iter().map(|(a, b)| (raw(a), raw(b))).collect())
    }

    /// 此刻对上的对接口。`ports` 是 [`DOCK_SLOTS`] 格的容器，里面有别的箱子，按方块名认。
    fn docked(&self, ports: Vec<[Coord; 3]>) -> Result<Vec<(BlockPos, BlockPos)>> {
        let Some(yard) = self.decks.yard.as_ref().filter(|_| !ports.is_empty()) else {
            return Ok(Vec::new());
        };
        let name = self.block_names_near()?;
        let mouth = |at: [Coord; 3]| {
            let d = dock(name(at)?)?;
            let toward = d.toward;
            let trade = if d.sends { Trade::Sends } else { Trade::Takes };
            Some(Mouth { toward, trade })
        };
        let aboard = ports.into_iter().filter_map(|at| {
            let (key, cell) = pocketed(BlockPos::new(at[0], at[1], at[2]))?;
            Some((key, cell, mouth(at)?))
        });
        let links = yard.fleet.docked(aboard, |p| mouth([p.x, p.y, p.z]));
        Ok(links.goods)
    }
}
