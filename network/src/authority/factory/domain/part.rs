//! 从 `domain` 拆出：`part`、`commit`、`current_rev` 等。

use super::*;

/// 重放用：某个工厂域名（可带 `@维度`）的当前修订。没有工厂线的宿主恒为 0，
/// 带工厂记录的日志因此拒绝开服，不会悄悄丢掉物品。
pub(in crate::authority) fn current_rev(st: &mut AuthorityState, name: &str) -> Result<u64> {
    let (_, dim) = split_qualified(name)?;
    st.in_dim(&dim, |st| st.factory.as_ref().map_or(0, FactoryHost::rev))
}

/// 重放用：重做一条工厂域记录并核对提交后的修订。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    name: &str,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    let (_, dim) = split_qualified(name)?;
    let stage = FactoryStage::decode(stage).map_err(|e| anyhow!("factory stage: {e}"))?;
    let rev = st.in_dim(&dim, |st| {
        st.ensure_factory()?;
        // 重放发生在第一次推进之前：先按当前世界登记机器，差量才落得下。
        st.sync_factory()?;
        let host = st
            .dim
            .factory
            .as_mut()
            .ok_or_else(|| anyhow!("no factory line to redo {name}"))?;
        // 和现场一样借着箱子提交，抽走的货才写得回去。
        let server = &mut st.dim.chests.containers;
        let (done, touched) = host.lend_chests(server, |host| host.commit(&stage));
        if touched {
            st.chests.mark_external();
        }
        done?;
        let host = st.factory.as_mut().context("no factory line")?;
        // 扣电由玩家差量恢复。窗口许可只属于当时那次在线会话，后续已获准的存取可独立重放。
        for entry in stage.ops() {
            if let Some(visit) = mw_mod_factory::frequency::Visit::logged(&entry.op) {
                host.close_frequency_window(visit.player);
            }
        }
        Ok::<_, anyhow::Error>(host.rev())
    })??;
    if rev != post_rev {
        bail!("domain {name} redone to revision {rev}");
    }
    Ok(())
}

/// 站点宿主的按钮查找：按页面当前内容核对按钮键。
pub(in super::super) fn site_button(
    sim: &mw_runtime::World,
    pos: [Coord; 3],
    key: &str,
) -> Option<mw_factory_host::SiteCommand> {
    let a = mw_packs::site_action(sim, pos, key)?;
    Some(mw_factory_host::SiteCommand {
        target: a.target.into_owned(),
        op: a.op.into_owned(),
        args: a.args.into_owned(),
    })
}

impl FactoryHost {
    /// 差量对应的日志部分；差量为空时没有。
    pub(in crate::authority) fn part(&self, stage: &FactoryStage) -> Option<Part> {
        if Stage::is_empty(stage) {
            return None;
        }
        Some(Part {
            name: FACTORY_ID.to_owned(),
            pre: self.rev,
            post: self.rev + 1,
            stage: Stage::encode(stage),
        })
    }

    /// 提交已核对的差量。空差量不改修订；落不下（件数对不上）说明状态与核对不一致，报错且不加修订。
    pub(in crate::authority) fn commit(&mut self, stage: &FactoryStage) -> Result<()> {
        if Stage::is_empty(stage) {
            return Ok(());
        }
        if let Err(e) = self.state.apply_stage(stage) {
            bail!("工厂差量落不下：{e}");
        }
        self.state.flush_labels(&self.mirror);
        self.rev += 1;
        Ok(())
    }
}
