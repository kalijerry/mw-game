//! 调度控制器在宿主这一侧：答机器状态和信号、记补单、停机和送出信号端口。

use crate::industry::Industry;
use crate::site_signal::{Port, Ports};
use crate::FactoryState;
use mw_controller::{Controller, Site, Status, Store};
use mw_machine::{Diagnosis, Resource};
use mw_mod_logistics::site::ChestAccess;
use mw_mod_machine::Workshop;
use mw_world::{BlockId, BlockPos, World};
use std::collections::{BTreeMap, BTreeSet};

/// 信号面序里朝上的那一面：只从顶上出信号，其余五面听。
const TOP: u8 = 1 << 2;
const SIDES: u8 = 0x3f & !TOP;

/// 一条等库网处理的补单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restock {
    /// 控制器和它线缆周围的格子，库网从里面认终端。
    pub cells: Vec<BlockPos>,
    /// 物品编号。
    pub item: u32,
    /// 现存加在途要补到几件。
    pub target: u64,
}

/// 这一格的方块和控制器状态对得上。
pub(super) fn matches(
    here: Option<BlockId>,
    controller: &Controller,
    plain: Option<BlockId>,
    dispatcher: Option<BlockId>,
) -> bool {
    let want = if controller.is_dispatcher() {
        dispatcher
    } else {
        plain
    };
    want.is_some() && here == want
}

pub(super) struct Host<'a, C> {
    pub shop: &'a Workshop,
    pub chests: &'a mut C,
    pub world: &'a World,
    pub reach: &'a BTreeMap<BlockPos, BlockPos>,
    pub at: BlockPos,
    pub items: u32,
    pub heard: [u8; 6],
    pub restocks: &'a mut BTreeMap<(BlockPos, u32), u64>,
}

impl<C: ChestAccess> Site for Host<'_, C> {
    fn store(&mut self, pos: BlockPos) -> Option<Store> {
        let peer = *self.reach.get(&pos)?;
        let factory = &self.shop.factory;
        super::open(
            factory,
            self.chests,
            self.world,
            pos,
            peer,
            Some(self.items),
        )
    }

    fn status(&mut self, pos: BlockPos) -> Option<Status> {
        self.reach.get(&pos)?;
        Some(match self.shop.diagnose(pos)? {
            Diagnosis::Running => Status::Running,
            Diagnosis::NoPower(_) => Status::NoPower,
            Diagnosis::Missing(short) => Status::Missing(
                short
                    .iter()
                    .filter_map(|s| match s.what {
                        Resource::Item(item) => Some((item, s.need)),
                        Resource::Fluid(_) => None,
                    })
                    .collect(),
            ),
            Diagnosis::OutputBlocked(_) | Diagnosis::FluidBlocked(_) => Status::Blocked,
            _ => Status::Idle,
        })
    }

    fn signal(&mut self) -> u8 {
        self.heard.into_iter().max().unwrap_or(0)
    }

    fn restock(&mut self, item: u32, target: u64) {
        let wanted = self.restocks.entry((self.at, item)).or_default();
        *wanted = (*wanted).max(target);
    }
}

impl Industry {
    /// 把各调度控制器停掉的机器落到机器上；不再点名的放开。
    pub(super) fn apply_holds(&mut self) {
        let want: BTreeSet<BlockPos> = self
            .controllers
            .units
            .values()
            .flat_map(|u| u.controller.stopped())
            .collect();
        let gone: Vec<BlockPos> = self.controllers.held.difference(&want).copied().collect();
        for pos in gone {
            self.shop.with_machine(pos, |m| m.set_held(false));
        }
        for &pos in &want {
            self.shop.with_machine(pos, |m| m.set_held(true));
        }
        self.controllers.held = want;
    }
}

impl super::Controllers {
    /// 调度控制器在信号电路上的端口。
    fn signal_ports(&self, out: &mut Ports) {
        for (&at, unit) in &self.units {
            if unit.controller.is_dispatcher() {
                let port: Port = (TOP, SIDES, unit.controller.output());
                out.insert(at, port);
            }
        }
    }
}

impl FactoryState {
    /// 全部送进信号电路的端口：站点和调度控制器。
    pub(crate) fn host_ports(&self) -> Ports {
        let mut out = self.site_ports();
        self.industry.controllers.signal_ports(&mut out);
        out
    }

    /// 电路给 `pos` 某面的读数归调度控制器时收下并返回真。
    pub(crate) fn controller_heard(&mut self, pos: BlockPos, face: u8, level: u8) -> bool {
        let unit = self.industry.controllers.units.get_mut(&pos);
        let Some(unit) = unit.filter(|u| u.controller.is_dispatcher()) else {
            return false;
        };
        if let Some(slot) = unit.heard.get_mut(usize::from(face)) {
            *slot = level;
        }
        true
    }

    /// 取走调度控制器下的补单，交给库网。
    pub fn take_restocks(&mut self) -> Vec<Restock> {
        let units = &self.industry.controllers.units;
        std::mem::take(&mut self.industry.controllers.restocks)
            .into_iter()
            .filter_map(|((at, item), target)| {
                let mut cells = units.get(&at)?.around.clone();
                cells.push(at);
                Some(Restock {
                    cells,
                    item,
                    target,
                })
            })
            .collect()
    }
}
