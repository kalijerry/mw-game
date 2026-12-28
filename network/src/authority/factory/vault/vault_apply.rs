//! 从 `vault` 拆出：`vault_apply`、`vault_events`、`tick_vault` 等。

use super::*;

/// 重放用：某条记录所在维度的库网修订。
pub(in crate::authority) fn current_rev(st: &mut AuthorityState, name: &str) -> Result<u64> {
    let (_, dim) = split_qualified(name)?;
    st.in_dim(&dim, |st| {
        st.factory.as_ref().map_or(0, FactoryHost::vault_rev)
    })
}

/// 重放用：按记录重新执行一次写操作。
///
/// 这里只动库网（背包一侧由玩家域自己重放）。做不成时库网没动，记一行并把修订对齐，不拒绝开服。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    name: &str,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    let (_, dim) = split_qualified(name)?;
    let (pos, body) = cells::split(stage)?;
    let op = VaultOp::decode(body).map_err(anyhow::Error::msg)?;
    st.in_dim(&dim, |st| {
        st.ensure_factory()?;
        st.sync_factory()?;
        let host = st
            .factory
            .as_mut()
            .ok_or_else(|| anyhow!("no factory line"))?;
        if !host.vault_apply(pos, &op) {
            eprintln!("mw-network: 重放库网操作没有成功，已略过：{op:?}");
        }
        if let Some(v) = host.vault.as_mut() {
            v.rev = post_rev;
        }
        Ok(())
    })?
}

impl FactoryHost {
    /// 执行一个写操作。成功时修订加一，失败时状态不变。
    pub(in crate::authority) fn vault_apply(&mut self, pos: [Coord; 3], op: &VaultOp) -> bool {
        if !self.vault_ready(pos, op) {
            return false;
        }
        let Some(v) = self.vault.as_mut() else {
            return false;
        };
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        if let VaultOp::Gear(GearOp::DiskFluid { pour, card, .. }) = op {
            let moved =
                mw_vault_host::tank_now(&mut self.state, &self.mirror, at).and_then(|now| {
                    let disk = card.stack(&v.items)?;
                    mw_vault_host::portable_pour(&v.items, disk, now, *pour)
                });
            let Some(moved) = moved else {
                return false;
            };
            mw_vault_host::tank_move(&mut self.state, &self.mirror, at, &moved, *pour);
            v.rev += 1;
            return true;
        }
        let done = v.net.apply_op(at, op, &v.items, Some(&self.state));
        v.rev += u64::from(done);
        done
    }

    pub(in super::super) fn vault_events(&mut self, events: &[WorldEvent]) {
        if let Some(v) = self.vault.as_mut() {
            v.net.apply(&self.mirror, events, events);
        }
    }

    /// 订单按游戏时间走。
    pub(in super::super) fn tick_vault(&mut self, dt_ms: u64) {
        if let Some(v) = self.vault.as_mut() {
            v.net.set_hall_compute(self.state.hall_compute());
            v.net
                .tick_orders(Some(&mut self.state), &self.mirror, &v.items, dt_ms);
        }
    }

    pub(in super::super) fn save_vault(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        match self.vault.as_mut() {
            Some(v) => {
                let mut failed = v.net.save_state(store, &v.items);
                if let Err(e) = store.write_state(REV_STATE, &v.rev.to_le_bytes()) {
                    failed.push(format!("{REV_STATE}：{e}"));
                }
                failed
            }
            None => Vec::new(),
        }
    }
}

impl AuthorityState {
    /// 写操作对应的日志部分：终端坐标后接操作编码。
    pub(in crate::authority) fn vault_part(&self, pos: [Coord; 3], op: &VaultOp) -> Option<Part> {
        let pre = self.factory.as_ref()?.vault_rev();
        let mut stage = cells::bytes(pos).to_vec();
        stage.extend(op.encode());
        Some(Part {
            name: qualify(VAULT_JOURNAL, &self.route.cur_dim),
            pre,
            post: pre + 1,
            stage,
        })
    }
}
