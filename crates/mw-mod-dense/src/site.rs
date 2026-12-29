//! 全部压机和烧结炉：跟踪方块、看摆法、向电网要电，回答读数和按钮。

use crate::ids::DenseIds;
use crate::layout::{field, ovens, Part, SENSITIVE};
use crate::power::Client;
use crate::row::{PressSet, Row, Work};
use crate::shared::{DenseDone, Shared};
use mw_endgame::dense_works::{Aim, Material, MATERIALS};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::{ChargeMode, Power};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 分级压机。
pub const PRESS: &str = "base:dense_press";
/// 约束烧结炉。
pub const FURNACE: &str = "base:constraint_furnace";
/// 去应力炉，贴着压机放。
pub const OVEN: &str = "base:relief_oven";
/// 电磁屏蔽板。
pub const SHIELD: &str = "base:mu_panel";
/// 压机每秒要多少电。
pub const PRESS_POWER: Power = 1_200;
/// 烧结炉每秒要多少电：用自带铜线圈，和用够冷的超导磁体。
pub const FURNACE_POWER: [Power; 2] = [2_400, 800];
/// 要接的最低电网档位。
pub const POWER_TIER: u8 = 5;
/// 本模块在电网端子里的名字。
const OWNER: &str = "dense_works";
/// 端子额定最高档位。
const TERMINAL_TIER: u8 = 7;

/// 拆掉或存档时留下的部分。
#[derive(Clone, Debug)]
pub(crate) struct Kept {
    pub work: Work,
    pub owed: Vec<(u32, u32)>,
    pub made: u64,
}

impl Kept {
    pub fn of(row: &Row) -> Self {
        Self {
            work: row.work,
            owed: row.owed.clone(),
            made: row.made,
        }
    }

    /// 放回同一种设备；换了设备的不认。
    pub fn restore(self, row: &mut Row) {
        if self.work.is_press() == row.work.is_press() {
            (row.work, row.owed, row.made) = (self.work, self.owed, self.made);
        }
    }
}

/// 全部设备，单机与独立服务端共用。
pub struct DenseSite {
    kinds: BTreeMap<BlockId, Part>,
    parts: BTreeMap<BlockPos, Part>,
    pub(crate) shared: Arc<RwLock<Shared>>,
    pub(crate) ids: Option<DenseIds>,
    /// 读档后或拆掉后等方块来认领的状态。
    pub(crate) pending: BTreeMap<BlockPos, Kept>,
}

impl DenseSite {
    /// 分级压机与约束烧结炉登记为电网端子的方块（含各朝向）。
    pub fn terminal_blocks(blocks: &dyn BlockRegistry) -> Vec<BlockId> {
        let mut out = Vec::new();
        for name in [PRESS, FURNACE] {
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
        ids: Option<DenseIds>,
    ) -> Self {
        let shared = Arc::new(RwLock::new(Shared::default()));
        if let Some(ids) = ids {
            let shared = shared.clone();
            factory.plant.add_client(Box::new(Client { shared, ids }));
        }
        let own = [
            (PRESS, Part::Press),
            (FURNACE, Part::Furnace),
            (OVEN, Part::Oven),
            (SHIELD, Part::Shield),
        ];
        let sensitive = SENSITIVE.iter().map(|&n| (n, Part::Sensitive));
        let mut kinds = BTreeMap::new();
        for (name, part) in own.into_iter().chain(sensitive) {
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

    /// 喂世界事件：设备、去应力炉、屏蔽板和磁敏设备一变就重新数。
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
        let press = |p: &BlockPos| match self.parts.get(p) {
            Some(Part::Press) => Some(true),
            Some(Part::Furnace) => Some(false),
            _ => None,
        };
        let pending = &mut self.pending;
        shared.rows.retain(|p, row| {
            let kept = press(p) == Some(row.work.is_press());
            if press(p).is_none() {
                pending.insert(*p, Kept::of(row));
            }
            kept
        });
        for &p in self.parts.keys() {
            let Some(is_press) = press(&p) else { continue };
            let row = shared.rows.entry(p).or_insert_with(|| Row::new(is_press));
            if is_press {
                row.ovens = ovens(p, &self.parts);
            } else {
                (row.sensitive, row.shields) = field(p, &self.parts);
            }
            if let Some(kept) = pending.remove(&p) {
                kept.restore(row);
            }
        }
        // 零容量、不漏电的储能当锚点，设备自己只做负载。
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

    /// 全部设备的位置，供宿主查磁体。
    pub fn devices(&self) -> Vec<BlockPos> {
        let shared = self.shared.read().unwrap_or_else(|e| e.into_inner());
        shared.rows.keys().copied().collect()
    }

    /// 告诉站点一处设备：冷却水分到需求的千分之几，贴着的超导磁体够不够冷。
    pub fn set_cooling(&mut self, conditions: impl Fn(BlockPos) -> (u64, bool)) {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        for (&p, row) in &mut shared.rows {
            (row.cold, row.field) = conditions(p);
        }
    }

    /// 改压机下一个坯的设置；没变、那里不是压机或料的序号不对时返回假。
    pub fn set_press(&mut self, pos: BlockPos, next: PressSet) -> bool {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        match shared.rows.get_mut(&pos).map(|r| &mut r.work) {
            Some(Work::Press { set, .. }) if usize::from(next.material) < MATERIALS.len() => {
                std::mem::replace(set, next) != next
            }
            _ => false,
        }
    }

    /// 改烧结炉下一颗的取向；没变或那里不是烧结炉时返回假。
    pub fn set_aim(&mut self, pos: BlockPos, next: Aim) -> bool {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        match shared.rows.get_mut(&pos).map(|r| &mut r.work) {
            Some(Work::Furnace { aim, .. }) => std::mem::replace(aim, next) != next,
            _ => false,
        }
    }

    /// 取走上次以来的进展。
    pub fn take_done(&mut self) -> DenseDone {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut shared.done)
    }
}

impl PressSet {
    /// 这个设置压的是哪种料。
    pub fn of(&self) -> &'static Material {
        &MATERIALS[usize::from(self.material)]
    }
}
