//! 跨维度供料要问库网的几件事。改库网走 `vault_apply` 的 `VaultOp::Supply`。

use super::*;
use mw_vault_host::Depot;

impl FactoryHost {
    /// 本维度在线的打包器和拆包器。
    pub(in crate::authority) fn supply_depots(&mut self) -> Vec<Depot> {
        let v = self.vault.as_mut();
        v.map_or_else(Vec::new, |v| v.net.depots(&mut self.state, &v.items))
    }

    /// 取走统筹台新做完的总单数和补产次数。
    pub(in crate::authority) fn take_works_milestones(&mut self) -> (u32, u32) {
        self.state.works_mut().take_milestones()
    }

    /// 打包器 `at` 能往外给几件 `item`。
    pub(in crate::authority) fn supply_spare(&mut self, at: BlockPos, item: &str) -> u64 {
        let v = self.vault.as_mut();
        v.map_or(0, |v| v.net.spare(at, item, &v.items))
    }

    /// 打包器 `at` 记着的清单已经是 `goods`。
    pub(in crate::authority) fn supply_asked(
        &self,
        at: BlockPos,
        goods: &Vec<(String, u64)>,
    ) -> bool {
        let v = self.vault.as_ref();
        v.is_none_or(|v| v.net.asks_match(at, goods, &v.items))
    }
}

#[cfg(test)]
impl FactoryHost {
    /// 测试用：`rack` 里插一张大盘。
    pub(in crate::authority) fn plug_disk_for_test(&mut self, rack: BlockPos) {
        let net = &mut self.vault.as_mut().unwrap().net;
        let disk = mw_vault_host::disk_for("vault_disk_5").unwrap();
        net.racks().insert(rack, 0, disk).unwrap();
    }

    /// 测试用：`at` 这张网常备 `n` 件 `item`。
    pub(in crate::authority) fn keep_for_test(&mut self, at: BlockPos, item: &str, n: u64) {
        let vault = self.vault.as_mut().unwrap();
        let item = vault.items.id(item).unwrap().0;
        assert!(vault.net.keep_stock(at, item, n));
    }
}
