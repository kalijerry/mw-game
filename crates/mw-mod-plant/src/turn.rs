//! 货不多时各出料口轮着发。各口的发车时刻是错开的，产物又常按整秒一批批出来，
//! 不轮的话同一个口每次都赶在前面，别的口后面接的厂房永远等不到料。

use mw_plant_line::Res;
use mw_world::BlockPos;

use crate::haul::{Floor, Haul};
use crate::view::{HallIo, PortKind};

impl Haul {
    /// 有车停在这个口前等着卸。
    pub(crate) fn queued(&self, port: BlockPos) -> bool {
        self.trips.iter().any(|t| t.to == port && t.left_ms == 0)
    }

    /// 装不满一车次的货此刻归不归 `port` 发。每种货各轮各的；堵着的口不参与。
    pub(crate) fn takes_turn(
        &self,
        floor: &Floor,
        io: &mut dyn HallIo,
        res: Res,
        port: BlockPos,
    ) -> bool {
        let all = floor.ports(PortKind::Out);
        let takers: Vec<_> = all
            .filter(|&p| !self.queued(p) && io.takes(p, res))
            .collect();
        let Res::Item(item) = res else {
            return true;
        };
        let turn = self.turns.get(&item).copied().unwrap_or(0);
        let at = turn.checked_rem(takers.len() as u64);
        at.is_some_and(|at| takers.get(at as usize) == Some(&port))
    }
}
