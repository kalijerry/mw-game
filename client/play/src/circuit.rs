//! 信号电路的单机接线：右键电路方块，把世界的方块变化报给电路，再写回外观。规则在 `mw-circuit`。
//!
//! 贴在机器、箱子上的信号件与开关件由工厂线推进，两边在每次推进电路时交换一次。
//! 联机时整套电路在服务端运行，本端只看到换过的方块。停放的维度照常运算，见 `dimension_clock`。

use crate::game::VoxelGame;
use crate::host::Host;
use crate::pack_ctx::PackEvent;
use crate::saving::Saving;
use crate::survival::Survival;
use mw_circuit::{Cell, Output, Piece, Pieces, Senses, Site};
use mw_mod_containers::hopper::HOPPER_PERIOD_MS;
use mw_save::StateStore;
use mw_stream::ChunkStreamer;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Coord, Registry, WorldEvent, CHUNK_SIZE};
use std::sync::Arc;
mod show;

/// 一个维度的信号电路，连同这一局的电路方块编号。
#[derive(Default)]
pub(crate) struct Circuits {
    site: Site,
    pieces: Arc<Pieces>,
    /// 警报器的信号变化，随下一次玩法包派发广播。
    pub(crate) heard: Vec<PackEvent>,
    /// 已经和工厂线对上现状。
    #[cfg(feature = "factory")]
    joined: bool,
}

fn cell(p: BlockPos) -> Cell {
    [p.x, p.y, p.z]
}

fn corner(c: mw_world::ChunkPos) -> Cell {
    [c.x, c.y, c.z].map(|v| v * mw_world::coord(CHUNK_SIZE))
}

impl Circuits {
    /// 这个编号是哪种电路方块。
    pub(crate) fn piece(&self, id: mw_world::BlockId) -> Option<Piece> {
        self.pieces.get(id)
    }

    pub(crate) fn site_mut(&mut self) -> &mut Site {
        &mut self.site
    }

    /// 读本维度的电路；没有存档就从空电路开始。读不出时记一行，由载入的方块重建接线。
    pub(crate) fn open(registry: &Registry, saving: Option<&Saving>) -> Self {
        let read = saving.map(|s| s.with_store(|st| st.read_state(mw_circuit::DOMAIN)));
        let site = match read {
            Some(Ok(Some(bytes))) => Site::load(&bytes),
            Some(Err(e)) => Err(e.to_string()),
            _ => Ok(Site::new()),
        };
        Self {
            site: site.unwrap_or_else(|e| {
                eprintln!("存档里的信号电路读不出：{e}，按方块重建");
                Site::new()
            }),
            pieces: Arc::new(Pieces::of_registry(registry)),
            heard: Vec::new(),
            #[cfg(feature = "factory")]
            joined: false,
        }
    }

    /// 写本维度的状态域，没有电路就删掉。
    pub(crate) fn save(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        match self.site.save() {
            Some(bytes) => store.write_state(mw_circuit::DOMAIN, &bytes),
            None => store.remove_state(mw_circuit::DOMAIN),
        }
        .map_err(|e| e.to_string())
    }

    /// 报告世界的变化。
    fn note(&mut self, world: &mw_world::World, events: &[WorldEvent]) {
        for e in events {
            match *e {
                WorldEvent::BlockChanged { pos, old, new } => {
                    let (old, new) = (self.pieces.get(old), self.pieces.get(new));
                    if old.is_some() || new.is_some() {
                        self.site.edit(cell(pos), new);
                    }
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    let any = chunk.present().any(|id| self.pieces.get(id).is_some());
                    if !any && self.site.is_empty() {
                        continue;
                    }
                    let min = corner(at);
                    let present: Vec<(Cell, Piece)> = any
                        .then(|| chunk.iter())
                        .into_iter()
                        .flatten()
                        .filter_map(|(p, id)| {
                            let at = [p.x, p.y, p.z].map(Coord::from);
                            let at = std::array::from_fn(|k| min[k] + at[k]);
                            Some((at, self.pieces.get(id)?))
                        })
                        .collect();
                    self.site.load_chunk(min, CHUNK_SIZE, &present);
                }
                WorldEvent::ChunkUnloaded(at) => self.site.unload_chunk(corner(at), CHUNK_SIZE),
            }
        }
    }

    /// 停放的维度：只运算，外观等玩家回来再换，免得攒下没人处理的世界事件。
    pub(crate) fn advance_parked(&mut self, simulation: &mut Host, now_ms: u64, sky: Senses) {
        self.site.sense(sky);
        self.hear_factory(simulation);
        self.hear_vault(simulation, now_ms);
        let out = self.site.advance_unseen(now_ms);
        self.tell_factory(simulation, &out);
        self.tell_hoppers(simulation);
    }

    /// 停放的维度一次最多推进多久。接了机器时两边每一拍都要交换。
    pub(crate) fn parked_slice_ms(&self, longest: u64) -> u64 {
        if self.site.has_ports() {
            longest.min(mw_circuit::LINK_MS)
        } else if self.site.has_receivers() {
            // 漏斗的停机记录随一次推进的时长增长，分短些省内存。
            longest.min(5 * HOPPER_PERIOD_MS)
        } else {
            longest
        }
    }

    /// 告诉漏斗在这次推进越过的各个搬运时刻有没有被停住，告诉合成器何时刚收到信号。
    fn tell_hoppers(&self, simulation: &mut Host) {
        let mut held = self.site.held_every(HOPPER_PERIOD_MS);
        held.retain(|(_, cells)| !cells.is_empty());
        let rises = self.site.rises();
        if held.is_empty() && rises.is_empty() && simulation.state().base.hopper_stops.is_empty() {
            return;
        }
        if let Some(state) = simulation.edit(crate::base_state::FURNACES_ID) {
            state.base.hopper_stops = held.into_iter().collect();
            state.base.crafter_pulses.extend(rises);
        }
    }

    /// 收下工厂那边的变化。要在推进电路之前调用。
    #[cfg(feature = "factory")]
    fn hear_factory(&mut self, simulation: &mut Host) {
        // 工厂按拍推进，可能落后世界不到一拍，对时要用它自己停在的时刻。
        let now = simulation.now_ms() - simulation.state().beat.owed_ms();
        let factory = simulation.state().factory.as_ref();
        if !factory.is_some_and(|f| !self.joined || f.has_circuit_links()) {
            return;
        }
        let state = simulation.edit(mw_mod_machine::MACHINE_ID);
        let Some(factory) = state.and_then(|s| s.factory.as_mut()) else {
            return;
        };
        if self.joined {
            factory.take_circuit_links().apply(&mut self.site);
        } else {
            factory.join_circuit(&mut self.site, now);
            self.joined = true;
        }
    }

    /// 库存信号口往外送的强度。要在工厂对接之后：对接会撤掉不认识的端口。
    #[cfg(feature = "vault")]
    fn hear_vault(&mut self, simulation: &Host, now_ms: u64) {
        if let Some(vault) = simulation.state().vault.as_ref() {
            for (p, level) in vault.signal_outputs() {
                self.site.emit(cell(p), level, now_ms);
            }
        }
    }

    #[cfg(not(feature = "vault"))]
    fn hear_vault(&mut self, _: &Host, _: u64) {}

    /// 把电路在开关件那几面的读数交给工厂。
    #[cfg(feature = "factory")]
    fn tell_factory(&self, simulation: &mut Host, out: &Output) {
        if out.ports.is_empty() {
            return;
        }
        let state = simulation.edit(mw_mod_machine::MACHINE_ID);
        if let Some(factory) = state.and_then(|s| s.factory.as_mut()) {
            factory.feed_circuit(&out.ports);
        }
    }

    #[cfg(not(feature = "factory"))]
    fn hear_factory(&mut self, _: &mut Host) {}

    #[cfg(not(feature = "factory"))]
    fn tell_factory(&self, _: &mut Host, _: &Output) {}
}
