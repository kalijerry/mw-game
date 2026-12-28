//! 跃迁门激活站点对外接口：追踪 `base:warp_gate_core` 方块、读写状态、管理勋章与幂等通关事件。

use crate::warp_gate_aids::AidBlocks;
use crate::warp_gate_cargo::WarpGateIds;
use crate::warp_gate_client::{Client, Row, Shared, WarpMilestones};
use mw_endgame::endgame_cls_reward::Medal;
use mw_endgame::warp_gate::sector::Sector;
use mw_endgame::warp_gate::Refusal;
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::ChargeMode;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::BTreeSet;
use std::sync::{Arc, RwLock};

pub use crate::warp_gate_reading::{FactoryVictory, WarpGateReading};

/// 跃迁门核心方块完整标识。
pub const WARP_GATE_CORE: &str = "base:warp_gate_core";
/// 本模块在电网端子里的名字。
const OWNER: &str = "warp_gate";
/// 跃迁门网格锚点额定最高档位（接收 5..=7 档电网供电）。
const ANCHOR_TIER: u8 = 7;

/// 跃迁门激活站点，单机与独立服务端共用。
pub struct WarpGateSite {
    block: Option<BlockId>,
    aids: AidBlocks,
    tracked: BTreeSet<BlockPos>,
    pub(crate) client: Client,
}

impl WarpGateSite {
    /// 把跃迁门客户端装进同一座工厂。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry, ids: WarpGateIds) -> Self {
        let client = Client {
            shared: Arc::new(RwLock::new(Shared::default())),
            ids: Arc::new(ids),
        };
        factory.plant.add_client(Box::new(client.clone()));
        Self {
            block: blocks.lookup(WARP_GATE_CORE),
            aids: AidBlocks::resolve(blocks),
            tracked: BTreeSet::new(),
            client,
        }
    }

    /// 根据世界事件跟踪放置、拆除或载入的跃迁门核心，并同步电网锚点。
    pub fn apply(&mut self, factory: &mut Factory, world: &dyn BlockAccess, events: &[WorldEvent]) {
        let Some(core) = self.block else { return };
        if events.is_empty() {
            return;
        }
        let mut changed = false;
        let mut removed = Vec::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if old == core && new != core {
                        self.tracked.remove(&pos);
                        removed.push(pos);
                        changed = true;
                    }
                    if new == core && self.tracked.insert(pos) {
                        changed = true;
                    }
                    let aid = |b| self.aids.contains(b);
                    changed |= old != new && (aid(old) || aid(new));
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| {
                        b == core || self.aids.contains(b)
                    }) =>
                {
                    // 门和工装可能隔着区块边界，来一个就重看一遍。
                    changed = true;
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if world.block(p) == Some(core) {
                                    self.tracked.insert(p);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if !changed {
            return;
        }
        let now = factory.plant.now_ms();
        let mut st = self
            .client
            .shared
            .write()
            .unwrap_or_else(|e| e.into_inner());
        for pos in removed {
            if let Some(row) = st.rows.remove(&pos) {
                st.pending.insert(pos, row.state.save());
            }
        }
        for &pos in &self.tracked {
            if world.block(pos) == Some(core) && !st.rows.contains_key(&pos) {
                let mut row = Row::new(now);
                if let Some(saved) = st.pending.remove(&pos) {
                    let _ = row.state.load(saved);
                }
                st.rows.insert(pos, row);
            }
        }
        // 工装变动之前的时间按原来的走完。
        st.elapse(now);
        for (pos, row) in &mut st.rows {
            // 区块流出时读不到，保留原来记下的。
            let mut aids = row.state.aids();
            self.aids.read(world, *pos, &mut row.buffered, &mut aids);
            row.state.set_aids(aids);
        }
        let want: Vec<(BlockPos, SiteSpec)> = st
            .rows
            .keys()
            .map(|&p| {
                (
                    p,
                    SiteSpec {
                        tier: ANCHOR_TIER,
                        width: 1,
                        priority: 0,
                        kind: SiteKind::Store {
                            capacity: 0,
                            leak: 0,
                            charge: ChargeMode::FreeOnly,
                        },
                    },
                )
            })
            .collect();
        factory.set_site_terminals_for(OWNER, &want);
        for (&pos, row) in st.rows.iter_mut() {
            row.index = factory.power.site_store(pos);
        }
    }

    /// 补接晚于站点出现的机器句柄。
    pub fn relink(&mut self, factory: &Factory) {
        let mut st = self
            .client
            .shared
            .write()
            .unwrap_or_else(|e| e.into_inner());
        for (&pos, row) in st.rows.iter_mut() {
            if row.machine.as_ref().is_none_or(|w| w.strong_count() == 0) {
                row.machine = factory
                    .machines
                    .machine_at(pos)
                    .and_then(|id| factory.plant.machine_handle(id));
            }
        }
    }

    /// 读取 `pos` 处跃迁门的当前状态。
    pub fn reading(&self, pos: BlockPos) -> Option<WarpGateReading> {
        let st = self.client.shared.read().unwrap_or_else(|e| e.into_inner());
        let row = st.rows.get(&pos)?;
        Some(WarpGateReading {
            ring: *row.state.ring(),
            demand: row.state.power_demand(row.grid_tier),
            aids: row.state.aids(),
            voyage: *row.state.voyage(),
            fuel: row.state.fuel(),
            step: row.state.step(),
            commission: *row.state.commission(),
            buffered: row.buffered,
            waiting: row.waiting,
            activated_at_ms: row.state.activated_at_ms(),
            blocked: row.state.blocked(row.grid_tier, row.powered),
            grid_tier: row.grid_tier,
            powered: row.powered,
            medals_mask: st.medals.mask(),
        })
    }

    /// 直接把一件扇区件放进工位（供互动接口或测试调用）；没有核心时是 `None`。
    pub fn place_sector(&mut self, pos: BlockPos, sector: Sector) -> Option<Result<u8, Refusal>> {
        let mut st = self
            .client
            .shared
            .write()
            .unwrap_or_else(|e| e.into_inner());
        st.rows.get_mut(&pos).map(|r| r.state.place(sector))
    }

    /// 直接向核心加注星核燃料。
    pub fn add_fuel(&mut self, pos: BlockPos, count: u64) -> bool {
        let mut st = self
            .client
            .shared
            .write()
            .unwrap_or_else(|e| e.into_inner());
        let Some(row) = st.rows.get_mut(&pos) else {
            return false;
        };
        row.state.add_fuel(count);
        true
    }

    /// 记入一枚终局勋章（幂等）。
    pub fn grant_medal(&mut self, medal: Medal) -> bool {
        let mut st = self
            .client
            .shared
            .write()
            .unwrap_or_else(|e| e.into_inner());
        if st.medals.has(medal) {
            return false;
        }
        let mut saved = st.medals.awarded();
        saved.push(medal);
        st.medals.load(&saved);
        true
    }

    /// 当前已获得的所有终局勋章（按枚举顺序）。
    pub fn medals(&self) -> Vec<Medal> {
        let st = self.client.shared.read().unwrap_or_else(|e| e.into_inner());
        st.medals.awarded()
    }

    /// 查询当前存档的工业通关记录（若尚未通关返回 `None`）。
    pub fn victory(&self) -> Option<FactoryVictory> {
        let st = self.client.shared.read().unwrap_or_else(|e| e.into_inner());
        let (pos, at_ms) = st.victory?;
        Some(FactoryVictory {
            pos,
            at_ms,
            medals: st.medals.awarded(),
        })
    }

    /// 取走上次以来的工程进展。
    pub fn take_milestones(&mut self) -> WarpMilestones {
        let shared = &self.client.shared;
        let mut st = shared.write().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut st.milestones)
    }

    /// 仅在首次激活后返回一次通关事件（幂等，跨存读档不重复触发）。
    pub fn take_victory_event(&mut self) -> Option<FactoryVictory> {
        let mut st = self
            .client
            .shared
            .write()
            .unwrap_or_else(|e| e.into_inner());
        if st.emitted {
            return None;
        }
        let (pos, at_ms) = st.victory?;
        st.emitted = true;
        Some(FactoryVictory {
            pos,
            at_ms,
            medals: st.medals.awarded(),
        })
    }
}
