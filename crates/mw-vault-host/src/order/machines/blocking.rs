//! 用实际输入仓和输入罐的占用情况判定是否阻塞送料。

use super::fluids::split_machine_id;
use super::Machines;
use mw_machine::Machine;
use mw_vault::blocking::{check_blocking, BlockingPolicy, BlockingTarget};
use mw_vault::card::{CardId, MachineId};
use mw_vault::engine::Stall;
use mw_world::BlockPos;

impl Machines<'_> {
    pub(super) fn check_feed_blocking(
        &self,
        machine: MachineId,
        pos: BlockPos,
        card: CardId,
    ) -> Result<(), Stall> {
        let Some(ports) = self.blocking_ports.filter(|ports| !ports.is_empty()) else {
            return Ok(());
        };
        let (port_id, _) = split_machine_id(machine);
        if !self
            .providers
            .position(port_id)
            .is_some_and(|port| ports.contains(&port))
        {
            return Ok(());
        }

        let factory = self.factory.as_ref().ok_or(Stall::Isolated)?;
        let target = factory
            .industry
            .read_machine(pos, blocking_target)
            .ok_or(Stall::Isolated)?;
        let policy = BlockingPolicy {
            blocking: true,
            ..BlockingPolicy::relaxed()
        };
        if check_blocking(&policy, &target, card).is_allowed() {
            Ok(())
        } else {
            Err(Stall::Busy)
        }
    }
}

fn blocking_target(machine: &Machine) -> BlockingTarget {
    BlockingTarget {
        occupied_items: machine.input.stock().map(|(_, n)| u64::from(n)).sum(),
        occupied_fluid_ml: machine
            .tanks_in
            .iter()
            .map(|t| u64::from(t.read().unwrap_or_else(|e| e.into_inner()).amount()))
            .sum(),
        ..BlockingTarget::default()
    }
}
