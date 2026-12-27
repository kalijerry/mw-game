//! 一段流体管为什么不送液。扫描线路时本来就有原因，这里按需重扫一次给界面用。

use super::super::tanks::Tanks;
use super::*;
use mw_logistics::net::Skipped;
use mw_world::BlockAccess;

struct Seen<'a> {
    factory: &'a Factory,
    tanks: &'a Tanks,
    world: &'a World,
}

impl Ends for Seen<'_> {
    fn is_endpoint(&self, p: BlockPos) -> bool {
        self.factory.machines.machine_at(p).is_some() || self.tanks.is_tank(self.world, p)
    }

    fn is_container(&self, p: BlockPos) -> bool {
        self.tanks.is_tank(self.world, p)
    }
}

impl FluidPipes {
    /// `cell` 所在的这段管子接不成线的原因；不是流体管、接得好好的，或旁边还有
    /// 没载入的区块（看不全，不下结论）时为 `None`。只读。
    pub fn refusal(
        &self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        tanks: &Tanks,
        cell: BlockPos,
    ) -> Option<Skipped> {
        if !self.has_cell(cell) {
            return None;
        }
        let ends = Seen {
            factory,
            tanks,
            world,
        };
        let why = scan(
            world,
            conduits.blocks(),
            conduits.tags(),
            &ends,
            &WithArrows(conduits.arrows()),
            cell,
        )
        .err()?;
        let unloaded =
            |c: BlockPos| super::super::nets::around(c).any(|n| world.block(n).is_none());
        match why {
            Skipped::NotConduit => None,
            Skipped::NoEndpoint(c) if unloaded(c) => None,
            other => Some(other),
        }
    }
}
