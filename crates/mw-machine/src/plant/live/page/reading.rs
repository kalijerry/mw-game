//! 复用实际推进使用的逐批授权位。

use super::super::ROWS;
use super::Page;
use crate::Machine;

impl Page {
    pub(in crate::plant::live) fn running_batches(
        &self,
        id: usize,
        machine: &Machine,
    ) -> Option<usize> {
        let row = self.ids.binary_search(&id).ok()?;
        let bid = &self.bids[self
            .bids
            .binary_search_by_key(&row, |bid| bid.row % ROWS)
            .ok()?];
        let on = self.on.get(bid.on.clone())?;
        if on.len() != machine.batches.len()
            || u64::MAX - machine.next_seq != bid.left.checked_sub(bid.count)?
        {
            return None;
        }

        // 在制申请后面只有已经获批并开工的申请，顺序与批次一致。
        let loads = self.running[bid.running.clone()].iter().chain(
            self.starts[bid.starts.clone()]
                .iter()
                .take(bid.count as usize),
        );
        if !machine
            .batches
            .iter()
            .map(|batch| machine.load(0, batch.mode, batch.min_tier))
            .eq(loads.copied())
        {
            return None;
        }
        Some(on.iter().filter(|&&powered| powered).count())
    }
}
