//! 强杀、断电或文件损坏之后仍要能开服：接不上的东西挪到一边留底，按最近一次完好的存档打开。

use super::{AuthorityConfig, AuthorityService};
use crate::authority::handoff::JournalUnusable;
use anyhow::{Context, Result};
use std::path::Path;
use std::sync::Arc;

impl AuthorityService {
    /// 从一致快照存档启动独占模拟线程并构建初始场景发布缓存。
    ///
    /// 最新一代存档读不出时退回上一代；交接日志接不上时放弃它，从存档打开。两种情况都不删
    /// 文件，经过记在 [`Self::recovery_notes`]。
    pub fn open(cfg: AuthorityConfig) -> Result<Arc<Self>> {
        let dir = cfg.save_dir.clone();
        let mut notes = Vec::new();
        if let Some(gen) = mw_save::set_aside_broken_generation(&dir)? {
            notes.push(note(format!(
                "最新一次存档读不出，已退回上一次。坏掉的文件在世界目录的 broken-save-{gen} 里"
            )));
        }
        match Self::start(cfg.clone(), notes.clone()) {
            Err(e) if e.downcast_ref::<JournalUnusable>().is_some() => {
                eprintln!("mw-network: {e:#}");
                let aside = set_aside_journal(&dir)?;
                notes.push(note(format!(
                    "上次退出前最后一段操作没能恢复，世界停在最近一次存档。日志留在世界目录的 {aside} 里"
                )));
                let service = Self::start(cfg, notes)?;
                // 立刻存一次，让存档认得新日志。
                service.save_at_boundary(&dir)?;
                Ok(service)
            }
            other => other,
        }
    }

    /// 开服时为了能打开而放弃了什么；正常打开为空。
    pub fn recovery_notes(&self) -> &[String] {
        &self.recovery_notes
    }
}

fn note(text: String) -> String {
    eprintln!("mw-network: {text}");
    text
}

/// 日志目录改名留底，返回新名字。
fn set_aside_journal(dir: &Path) -> Result<String> {
    let name = (1..)
        .map(|n| format!("journal.broken-{n}"))
        .find(|name| !dir.join(name).exists())
        .context("no free journal backup name")?;
    std::fs::rename(dir.join("journal"), dir.join(&name)).context("set aside journal")?;
    Ok(name)
}
