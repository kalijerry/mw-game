//! 生物倒地状态集合（`down_actors`）：工作犬等被打倒下期间置位，按玩家授权区块编码下发。

use super::{wire, AuthorityGrants, Wildlife};
use anyhow::{anyhow, Result};
use mw_mod_actors::ActorsRead;
use mw_session::PlayerId;
use std::collections::BTreeSet;

impl Wildlife {
    /// 标记生物 `id` 当前处于倒地状态（供击中当刻立即对客户端生效）。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(in crate::authority) fn mark_down(&mut self, id: u64) {
        self.down_actors.insert(id);
    }

    /// 用权威倒地集合覆盖镜像（恢复或消失的个体自动清除）。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(in crate::authority) fn sync_down(&mut self, ids: BTreeSet<u64>) {
        self.down_actors = ids;
    }

    /// 按 `player` 的已授权且已加载区块编码可见生物的倒地编号列表。
    pub(super) fn encode_down_actors(
        &self,
        player: PlayerId,
        grants: &AuthorityGrants,
    ) -> Result<Vec<u8>> {
        let mut ids = Vec::new();
        for &id in &self.down_actors {
            let Some(rec) = self.actors.book().get(id) else {
                continue;
            };
            let pos = wire::chunk(rec.pose.pos_mm);
            if self.loaded.contains(&pos) && grants.subscription(player, pos).is_some() {
                ids.push(id);
            }
        }
        mw_wire::encode_actor_downs(&ids).map_err(|e| anyhow!("actor down frame {e:?}"))
    }
}
