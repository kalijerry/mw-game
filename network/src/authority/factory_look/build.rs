//! 合同验收后工地上长出的实物：按清单一批批落进地形，先写交接日志。
//!
//! 只填空气和水；被别的东西占着的格子放弃，区块没载入的留到下次。重放时清单里剩下的格子
//! 已经有方块，会被跳过，所以不会重复放。

use crate::authority::state::AuthorityState;
use mw_world::BlockPos;

/// 一拍最多长几格。
const PER_STEP: usize = 48;

impl AuthorityState {
    pub(in crate::authority) fn land_contract_builds(&mut self) -> anyhow::Result<()> {
        let Some(host) = self.factory.as_ref() else {
            return Ok(());
        };
        if host.contract_builds().next().is_none() {
            return Ok(());
        }
        let name = self.block_names_near()?;
        let mut edits = Vec::new();
        let mut settled: Vec<BlockPos> = Vec::new();
        let mut taken = 0;
        for (pos, block) in host.contract_builds() {
            if taken == PER_STEP {
                break;
            }
            let Some(there) = name([pos.x, pos.y, pos.z]) else {
                continue;
            };
            taken += 1;
            let free = there == "base:air" || there.starts_with("base:water");
            let id = self.catalog.block_names.iter().position(|n| n == block);
            match id.filter(|_| free) {
                Some(id) => edits.push((pos, mw_world::BlockId(id as u32))),
                None => settled.push(pos),
            }
        }
        drop(name);
        let cells: Vec<BlockPos> = edits.iter().map(|e| e.0).collect();
        if self.land_block_edits(edits) {
            settled.extend(cells);
        }
        if let Some(host) = self.factory.as_mut() {
            host.contract_built(&settled);
        }
        Ok(())
    }
}
