//! 跃迁门激活站点对外接口：追踪 `base:warp_gate_core` 方块、读写状态、管理勋章与幂等通关事件。

use crate::gravity::FIELD_BUFFER;
use crate::warp_gate_client::{Client, Row, Shared, WarpGateIds};
use mw_endgame::endgame_cls_reward::Medal;
use mw_endgame::warp_gate::commission::Commission;
use mw_endgame::warp_gate::{WarpGateBlocked, WarpSegment, WarpStep};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::ChargeMode;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::BTreeSet;
use std::sync::{Arc, RwLock};

/// 跃迁门核心方块完整标识。
pub const WARP_GATE_CORE: &str = "base:warp_gate_core";
/// 本模块在电网端子里的名字。
const OWNER: &str = "warp_gate";
/// 跃迁门网格锚点额定最高档位（接收 5..=7 档电网供电）。
const ANCHOR_TIER: u8 = 7;

/// 一座跃迁门核心的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarpGateReading {
    /// 已安装分段位掩码（低 4 位）。
    pub segments_mask: u8,
    /// 已装填星核燃料份数。
    pub fuel: u64,
    /// 眼下该走的一步；缺料或已激活时没有。
    pub step: Option<WarpStep>,
    /// 各段验收、试点火与充能的进度。
    pub commission: Commission,
    /// 门下有没有场缓冲器。
    pub buffered: bool,
    /// 首次激活完成时刻（游戏毫秒）。
    pub activated_at_ms: Option<u64>,
    /// 未能继续充能的原因（若已激活为 `AlreadyActivated`）。
    pub blocked: Option<WarpGateBlocked>,
    /// 当前接入电网档位。
    pub grid_tier: u8,
    /// 当前是否拿到满额供电。
    pub powered: bool,
    /// 当前勋章簿位掩码。
    pub medals_mask: u16,
}

/// 工业主线（跃迁门）权威通关事件载荷。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoryVictory {
    /// 触发通关的跃迁门核心坐标（64 位 `Coord`）。
    pub pos: BlockPos,
    /// 首次激活的游戏毫秒时刻。
    pub at_ms: u64,
    /// 触发时刻已获得的勋章快照。
    pub medals: Vec<Medal>,
}

/// 跃迁门激活站点，单机与独立服务端共用。
pub struct WarpGateSite {
    block: Option<BlockId>,
    buffer: Option<BlockId>,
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
            buffer: blocks.lookup(FIELD_BUFFER),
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
                    let buffer = |b| Some(b) == self.buffer;
                    changed |= old != new && (buffer(old) || buffer(new));
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| {
                        b == core || Some(b) == self.buffer
                    }) =>
                {
                    // 门和缓冲器可能隔着区块边界，来一个就重看一遍。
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
        // 缓冲器变动之前的时间按原来的走完。
        st.elapse(now);
        for (pos, row) in &mut st.rows {
            // 区块流出时读不到，保留原来记下的。
            if let Some(below) = world.block(pos.offset([0, -1, 0])) {
                row.buffered = Some(below) == self.buffer;
            }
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
            segments_mask: row.state.segments_mask(),
            fuel: row.state.fuel(),
            step: row.state.step(),
            commission: *row.state.commission(),
            buffered: row.buffered,
            activated_at_ms: row.state.activated_at_ms(),
            blocked: row.state.blocked(row.grid_tier, row.powered),
            grid_tier: row.grid_tier,
            powered: row.powered,
            medals_mask: st.medals.mask(),
        })
    }

    /// 直接安装一个分段（供互动接口或测试调用）；未找到核心时返回 `false`。
    pub fn install_segment(&mut self, pos: BlockPos, seg: WarpSegment) -> bool {
        let mut st = self
            .client
            .shared
            .write()
            .unwrap_or_else(|e| e.into_inner());
        st.rows
            .get_mut(&pos)
            .is_some_and(|r| r.state.install_segment(seg))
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

    /// 取走上次以来新验收过的分段数和试点火成功次数。
    pub fn take_milestones(&mut self) -> (u32, u32) {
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
