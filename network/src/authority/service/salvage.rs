//! 强杀、断电或文件损坏之后仍要能开服：接不上的东西挪到一边留底，按最近一次完好的存档打开。

use super::{AuthorityConfig, AuthorityService};
use crate::authority::handoff::JournalUnusable;
use crate::authority::handoff_replay::BadRecord;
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
        let mut opened = Self::start(cfg.clone(), notes.clone(), u64::MAX);
        if let Some(seq) = bad_record(&opened) {
            // 只丢坏记录和它之后的；原日志另抄一份留底。
            let aside = copy_journal(&dir)?;
            let mut kept = notes.clone();
            kept.push(note(format!(
                "有一步操作没能恢复，它和之后的操作丢了，之前的都在。日志抄在世界目录的 {aside} 里"
            )));
            let service = Self::start(cfg.clone(), kept, seq);
            match service {
                Ok(service) => {
                    service.save_at_boundary(&dir)?;
                    return Ok(service);
                }
                Err(e) => opened = Err(e),
            }
        }
        match opened {
            Err(e) if e.downcast_ref::<JournalUnusable>().is_some() => {
                eprintln!("mw-network: {e:#}");
                let aside = set_aside_journal(&dir)?;
                notes.push(note(format!(
                    "上次退出前最后一段操作没能恢复，世界停在最近一次存档。日志留在世界目录的 {aside} 里"
                )));
                let service = Self::start(cfg, notes, u64::MAX)?;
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

fn bad_record(opened: &Result<Arc<AuthorityService>>) -> Option<u64> {
    let e = opened.as_ref().err()?;
    eprintln!("mw-network: {e:#}");
    e.downcast_ref::<BadRecord>().map(|bad| bad.seq)
}

fn free_name(dir: &Path) -> Result<String> {
    (1..)
        .map(|n| format!("journal.broken-{n}"))
        .find(|name| !dir.join(name).exists())
        .context("no free journal backup name")
}

/// 把日志目录抄一份留底，返回副本名字。
fn copy_journal(dir: &Path) -> Result<String> {
    let name = free_name(dir)?;
    std::fs::create_dir(dir.join(&name))?;
    for file in std::fs::read_dir(dir.join("journal"))? {
        let file = file?;
        std::fs::copy(file.path(), dir.join(&name).join(file.file_name()))?;
    }
    Ok(name)
}

/// 日志目录改名留底，返回新名字。
fn set_aside_journal(dir: &Path) -> Result<String> {
    let name = free_name(dir)?;
    std::fs::rename(dir.join("journal"), dir.join(&name)).context("set aside journal")?;
    Ok(name)
}
