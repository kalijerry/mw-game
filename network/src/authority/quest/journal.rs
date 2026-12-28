//! `quest_state` 域的存档与交接日志：存档是 `[rev][clock][账本 JSON]`，日志只记改动的任务记录。

use super::QuestHost;
use crate::authority::handoff_hook::Part;
use crate::authority::state::AuthorityState;
use anyhow::{ensure, Context, Result};
use mw_packs::quests::{Ledger, Progress};
use mw_runtime::StateStore;

/// 存档域名与交接日志域名。
pub(in crate::authority) const DOMAIN: &str = "quest_state";

impl QuestHost {
    pub(super) fn load(&mut self, store: &mut dyn StateStore) -> Result<()> {
        let Some(bytes) = store.read_state(DOMAIN)? else {
            return Ok(());
        };
        ensure!(bytes.len() >= 16, "{DOMAIN} too short");
        self.rev = u64::from_le_bytes(bytes[..8].try_into()?);
        self.base_ms = u64::from_le_bytes(bytes[8..16].try_into()?);
        self.ledger = serde_json::from_slice(&bytes[16..]).context("decode quest ledger")?;
        Ok(())
    }

    /// 安全边界持久化；从没有过进度的世界不写这个域。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        self.made.save(store)?;
        if self.rev == 0 && self.ledger == Ledger::default() {
            return Ok(());
        }
        let mut out = self.rev.to_le_bytes().to_vec();
        out.extend_from_slice(&self.clock().to_le_bytes());
        serde_json::to_writer(&mut out, &self.ledger)?;
        store.write_state(DOMAIN, &out)?;
        Ok(())
    }

    /// 把某队改动的记录写成交接日志的一部分。
    pub(super) fn part(&self, team: u64, changes: &Progress) -> Result<Part> {
        let post = self.rev.saturating_add(1);
        let mut stage = post.to_le_bytes().to_vec();
        stage.extend_from_slice(&team.to_le_bytes());
        serde_json::to_writer(&mut stage, changes)?;
        Ok(Part {
            name: DOMAIN.to_owned(),
            pre: self.rev,
            post,
            stage,
        })
    }

    /// 日志写成功后记进账本。
    pub(super) fn apply(&mut self, team: u64, changes: &Progress) {
        self.rev = self.rev.saturating_add(1);
        self.ledger.team_mut(team).apply(changes);
    }
}

/// 崩溃重放。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    ensure!(stage.len() > 16, "{DOMAIN} stage too short");
    let rev = u64::from_le_bytes(stage[..8].try_into()?);
    ensure!(rev == post_rev, "{DOMAIN} stage revision mismatch");
    let team = u64::from_le_bytes(stage[8..16].try_into()?);
    let changes: Progress = serde_json::from_slice(&stage[16..]).context("decode quest stage")?;
    st.story.quest.ledger.team_mut(team).apply(&changes);
    st.story.quest.rev = rev;
    Ok(())
}

/// 当前修订号。
pub(in crate::authority) fn current_rev(st: &AuthorityState) -> u64 {
    st.story.quest.rev
}
