//! 全部控制柜：跟踪方块、重新数塔、向电网要电，回答读数和按钮。

use crate::ids::QuantumIds;
use crate::power::Client;
use crate::shared::{QuantumDone, Shared};
use crate::tower::{survey, Part};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::{ChargeMode, Power};
use mw_quantum::{plan, Block, Distance, Machine, Plan, Rig, Runner, Task};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 两种控制柜。
pub const CABINETS: [(&str, Machine); 2] = [
    ("base:quantum_cabinet", Machine::General),
    ("base:quantum_annealer", Machine::Special),
];
/// 一级稀释制冷。
pub const STAGE: &str = "base:dilution_stage";
/// 芯片座。
pub const MOUNT: &str = "base:chip_mount";
/// 电磁屏蔽板。
pub const SHIELD: &str = "base:mu_panel";
/// 会吵到芯片的大电机、起重机、压缩机和强磁场。
const NOISY: [&str; 13] = [
    "base:plant_pump",
    "base:press_pump",
    "base:dense_compressor",
    "base:constraint_furnace",
    "base:cask_crane_t6",
    "base:quay_crane_t4",
    "base:stacker_crane_t4",
    "base:turbine_unit_t2",
    "base:turbine_unit_large_t4",
    "base:turbine_unit_large_t6",
    "base:turbine_generator_t6",
    "base:pump_unit_large_t4",
    "base:pump_unit_large_t6",
];
/// 两种控制柜每秒要多少电，与 [`Machine`] 同序。
pub const POWER: [Power; 2] = [1_800, 600];
/// 要接的最低电网档位。
pub const POWER_TIER: u8 = 6;
/// 本模块在电网端子里的名字。
const OWNER: &str = "quantum";
/// 端子额定最高档位。
const TERMINAL_TIER: u8 = 7;

/// 一台控制柜的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuantumReading {
    /// 塔和装上的东西。
    pub rig: Rig,
    /// 设置和在算的题。
    pub runner: Runner,
    /// 停着的原因。
    pub wait: Option<Block>,
    /// 配比卡没搬走，不再开新题。
    pub full: bool,
    /// 下一道题的打算；开不了工时没有。
    pub plan: Option<Plan>,
    /// 手头几盘题带。
    pub tapes: u32,
    /// 航线还管多久，毫秒。
    pub route_left: u64,
    /// 排产还管多久，毫秒。
    pub schedule_left: u64,
}

/// 全部量子机，单机与独立服务端共用。
pub struct QuantumSite {
    kinds: BTreeMap<BlockId, Part>,
    parts: BTreeMap<BlockPos, Part>,
    pub(crate) shared: Arc<RwLock<Shared>>,
    pub(crate) ids: Option<QuantumIds>,
    /// 读档后或拆掉后等方块来认领的状态和欠着的卡。
    pub(crate) pending: BTreeMap<BlockPos, (Runner, u32)>,
}

impl QuantumSite {
    /// 量子机登记为电网端子的控制柜方块（含各朝向）。
    pub fn terminal_blocks(blocks: &dyn BlockRegistry) -> Vec<BlockId> {
        let mut out = Vec::new();
        for &(name, _) in &CABINETS {
            if let Some(first) = blocks.lookup(name) {
                let turns = blocks.state(first).map_or(1, |s| s.kind.variants());
                out.extend((0..u32::from(turns)).map(|i| BlockId(first.0 + i)));
            }
        }
        out
    }

    /// 把客户端装进工厂。物品表缺料时站点不起作用。
    pub fn install(
        factory: &mut Factory,
        blocks: &dyn BlockRegistry,
        ids: Option<QuantumIds>,
    ) -> Self {
        let shared = Arc::new(RwLock::new(Shared::default()));
        if let Some(ids) = ids {
            let shared = shared.clone();
            factory.plant.add_client(Box::new(Client { shared, ids }));
        }
        let cabinets = CABINETS.iter().map(|&(n, m)| (n, Part::Cabinet(m)));
        let rest = [
            (STAGE, Part::Stage),
            (MOUNT, Part::Mount),
            (SHIELD, Part::Shield),
        ];
        let noisy = NOISY.iter().map(|&n| (n, Part::Noisy));
        let mut kinds = BTreeMap::new();
        for (name, part) in cabinets.chain(rest).chain(noisy) {
            // 会转向的方块每个朝向一个编号。
            if let Some(first) = blocks.lookup(name) {
                let turns = blocks.state(first).map_or(1, |s| s.kind.variants());
                kinds.extend((0..u32::from(turns)).map(|i| (BlockId(first.0 + i), part)));
            }
        }
        Self {
            kinds,
            parts: BTreeMap::new(),
            shared,
            ids,
            pending: BTreeMap::new(),
        }
    }

    /// 喂世界事件：塔、屏蔽板和大电机一变就重新数。
    pub fn apply(&mut self, factory: &mut Factory, world: &dyn BlockAccess, events: &[WorldEvent]) {
        let mut changed = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    changed |= match self.kinds.get(&new) {
                        Some(&part) => self.parts.insert(pos, part) != Some(part),
                        None => self.parts.remove(&pos).is_some(),
                    };
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| self.kinds.contains_key(&b)) =>
                {
                    let cells = (0..CHUNK_SIZE.pow(3)).map(|i| {
                        let (n, s) = (i, CHUNK_SIZE);
                        c.origin().offset([n / s / s, n / s % s, n % s])
                    });
                    for p in cells {
                        if let Some(&part) = world.block(p).and_then(|b| self.kinds.get(&b)) {
                            changed |= self.parts.insert(p, part) != Some(part);
                        }
                    }
                }
                _ => {}
            }
        }
        if changed {
            self.refresh(factory);
        }
    }

    fn refresh(&mut self, factory: &mut Factory) {
        let Some(ids) = self.ids else { return };
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        // 摆法变之前的时间按原来的摆法走完。
        shared.elapse(factory.plant.now_ms(), &ids);
        let cabinets: BTreeMap<BlockPos, Machine> = (self.parts.iter())
            .filter_map(|(&p, part)| match part {
                Part::Cabinet(machine) => Some((p, *machine)),
                _ => None,
            })
            .collect();
        let pending = &mut self.pending;
        shared.rows.retain(|p, row| {
            let kept = cabinets.get(p) == Some(&row.machine);
            if !kept && !cabinets.contains_key(p) {
                pending.insert(*p, (row.runner, row.owed));
            }
            kept
        });
        for (&p, &machine) in &cabinets {
            let row = shared.rows.entry(p).or_default();
            row.machine = machine;
            row.tower = survey(p, machine, &self.parts);
            if let Some((runner, owed)) = pending.remove(&p) {
                (row.runner, row.owed) = (runner, owed);
            }
        }
        // 零容量、不漏电的储能当锚点，控制柜自己只做负载。
        let spec = SiteSpec {
            tier: TERMINAL_TIER,
            width: 1,
            priority: 0,
            kind: SiteKind::Store {
                capacity: 0,
                leak: 0,
                charge: ChargeMode::FreeOnly,
            },
        };
        let want: Vec<_> = shared.rows.keys().map(|&p| (p, spec)).collect();
        factory.set_site_terminals_for(OWNER, &want);
        for (&p, row) in &mut shared.rows {
            row.index = factory.power.site_store(p);
        }
    }

    /// 补接晚于站点出现的机器句柄。
    pub fn relink(&mut self, factory: &Factory) {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        for (&p, row) in &mut shared.rows {
            if row.tray.as_ref().is_none_or(|w| w.strong_count() == 0) {
                let id = factory.machines.machine_at(p);
                row.tray = id.and_then(|id| factory.plant.machine_handle(id));
            }
        }
    }

    /// 告诉站点各控制柜的冷却水分到需求的千分之几。
    pub fn set_cooling(&mut self, permille: impl Fn(BlockPos) -> u64) {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        for (&p, row) in &mut shared.rows {
            row.cooling = permille(p);
        }
    }

    /// `pos` 处控制柜的读数；`now_ms` 是现在的游戏时间。
    pub fn reading(&self, pos: BlockPos, now_ms: u64) -> Option<QuantumReading> {
        let ids = self.ids?;
        let shared = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let row = shared.rows.get(&pos)?;
        let (rig, tapes) = (row.rig(&ids), row.tapes(&ids));
        Some(QuantumReading {
            rig,
            runner: row.runner,
            wait: row.runner.wait(&rig, tapes),
            full: row.owed > 0,
            plan: plan(&rig, row.runner.task, row.runner.distance).ok(),
            tapes,
            route_left: shared.route_until.saturating_sub(now_ms),
            schedule_left: shared.schedule_until.saturating_sub(now_ms),
        })
    }

    /// 改下一道算什么；没变或改不了返回假。
    pub fn set_task(&mut self, pos: BlockPos, task: Task) -> bool {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let row = shared.rows.get_mut(&pos);
        row.is_some_and(|r| r.runner.set_task(r.machine, task))
    }

    /// 改纠错距离；没变或那里不是通用机返回假。
    pub fn set_distance(&mut self, pos: BlockPos, distance: Distance) -> bool {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let row = shared.rows.get_mut(&pos);
        row.filter(|r| r.machine == Machine::General)
            .is_some_and(|r| r.runner.set_distance(distance))
    }

    /// 航线在 `now_ms` 是否有效。
    pub fn routed(&self, now_ms: u64) -> bool {
        let shared = self.shared.read().unwrap_or_else(|e| e.into_inner());
        shared.route_until > now_ms
    }

    /// 排产在 `now_ms` 是否有效。
    pub fn scheduled(&self, now_ms: u64) -> bool {
        let shared = self.shared.read().unwrap_or_else(|e| e.into_inner());
        shared.schedule_until > now_ms
    }

    /// 取走攒下的算力点。
    pub fn take_points(&mut self) -> u64 {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut shared.points)
    }

    /// 取走上次以来的进展。
    pub fn take_done(&mut self) -> QuantumDone {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut shared.done)
    }
}
