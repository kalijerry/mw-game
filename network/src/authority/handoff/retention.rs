//! 交接日志自动回收策略、可恢复代/备份保护水位计算与可观测指标快照。

use super::JOURNAL_DOMAIN;
use mw_journal::JournalMetrics;
use mw_save::backup::BACKUPS_DIR;
use mw_save::generation::{DirIo, Manifest, SaveIo};
use std::fs;
use std::path::Path;

/// 交接日志自动回收与保护水位配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JournalRetentionConfig {
    /// 是否在每次确认检查点/存档完成后自动回收安全封口段。
    pub auto_prune: bool,
    /// 额外保留的尾部序号数量（从安全水位向前多留这段历史）。
    pub keep_tail_seqs: u64,
    /// 是否扫描 `<world_dir>/backups/` 并保护所有备份快照仍依赖的日志段。
    pub protect_backups: bool,
    /// 可选的显式外部保护水位上限（高于此值的序号不会被回收）。
    pub protected_upto: Option<u64>,
    /// 单段容量上限（字节）；`None` 时使用 `mw_journal::DEFAULT_SEGMENT_CAP`。
    pub segment_cap: Option<u64>,
}

impl Default for JournalRetentionConfig {
    fn default() -> Self {
        Self {
            auto_prune: true,
            keep_tail_seqs: 0,
            protect_backups: true,
            protected_upto: None,
            segment_cap: None,
        }
    }
}

/// 交接日志运行态与启动重放的可观测指标快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JournalMetricsSnapshot {
    /// 当前已封口（非活跃）日志段数。
    pub sealed_segments: usize,
    /// 当前活跃日志段有效字节数。
    pub active_bytes: u64,
    /// 当前磁盘上保留日志总有效字节数。
    pub total_bytes: u64,
    /// 本进程累计已回收的封口日志段数。
    pub pruned_segments: u64,
    /// 本进程累计已回收字节数。
    pub pruned_bytes: u64,
    /// 当前保留的最低日志序号；空日志为 `None`。
    pub oldest_seq: Option<u64>,
    /// 下一条即将分配的日志序号。
    pub next_seq: u64,
    /// 最近一次检查点计算出的安全回收水位。
    pub last_safe_watermark: Option<u64>,
    /// 开服重放耗时（毫秒）。
    pub startup_replay_ms: u64,
    /// 开服重放耗时（微秒）。
    pub startup_replay_us: u64,
    /// 开服重放处理的操作数（重做 + 跳过 + 封存）。
    pub startup_replayed_ops: usize,
}

impl JournalMetricsSnapshot {
    pub(super) fn from_journal(
        m: JournalMetrics,
        last_safe_watermark: Option<u64>,
        startup_replay_us: u64,
        startup_replayed_ops: usize,
    ) -> Self {
        Self {
            sealed_segments: m.sealed_segments,
            active_bytes: m.active_bytes,
            total_bytes: m.total_bytes,
            pruned_segments: m.pruned_segments,
            pruned_bytes: m.pruned_bytes,
            oldest_seq: m.oldest_seq,
            next_seq: m.next_seq,
            last_safe_watermark,
            startup_replay_ms: startup_replay_us / 1_000,
            startup_replay_us,
            startup_replayed_ops,
        }
    }
}

enum DirWatermark {
    Upto(u64),
    ForeignInstance,
    Unreadable,
}

/// 计算可安全回收的最大日志序号（保守原则：任一可恢复代缺失或校验不完整时拒绝越界回收）。
pub(in crate::authority) fn safe_watermark(
    dir: &Path,
    instance: u64,
    cfg: JournalRetentionConfig,
) -> Option<u64> {
    let DirWatermark::Upto(mut watermark) = dir_min_applied_upto(dir, instance) else {
        return None;
    };
    if cfg.protect_backups {
        if let Ok(entries) = fs::read_dir(dir.join(BACKUPS_DIR)) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let digits = name
                    .strip_prefix("b.")
                    .or_else(|| name.strip_prefix("pre-restore."));
                if !digits.is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())) {
                    continue;
                }
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                match dir_min_applied_upto(&path, instance) {
                    DirWatermark::Upto(upto) => watermark = watermark.min(upto),
                    DirWatermark::ForeignInstance => {}
                    DirWatermark::Unreadable => return None,
                }
            }
        }
    }
    if let Some(cap) = cfg.protected_upto {
        watermark = watermark.min(cap);
    }
    Some(watermark.saturating_sub(cfg.keep_tail_seqs))
}

fn dir_min_applied_upto(dir: &Path, instance: u64) -> DirWatermark {
    let manifests = list_manifest_gens(dir);
    if !manifests.is_empty() {
        return generational_min_upto(dir, instance, &manifests);
    }
    legacy_applied_upto(dir, instance)
}

fn list_manifest_gens(dir: &Path) -> Vec<u64> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(s) = name
            .strip_prefix("save.")
            .and_then(|s| s.strip_suffix(".manifest"))
        {
            if let Ok(g) = s.parse::<u64>() {
                out.push(g);
            }
        }
    }
    out.sort_unstable();
    out
}

fn generational_min_upto(dir: &Path, instance: u64, gens: &[u64]) -> DirWatermark {
    let Ok(io) = DirIo::open_readonly(dir) else {
        return DirWatermark::Unreadable;
    };
    let mut min_upto: Option<u64> = None;
    let mut saw_foreign = false;
    for &gen in gens {
        let Some(manifest) = io
            .read(&format!("save.{gen}.manifest"))
            .ok()
            .and_then(|raw| Manifest::from_text(&String::from_utf8_lossy(&raw)).ok())
            .filter(|m| m.gen == gen)
            .filter(|m| {
                io.read(&m.meta.name)
                    .is_ok_and(|meta| m.meta.matches(&meta))
            })
        else {
            continue;
        };
        let upto = match manifest.domains.get(JOURNAL_DOMAIN) {
            None => 0,
            Some(fref) => {
                let parsed = io
                    .read(&fref.name)
                    .ok()
                    .filter(|b| fref.matches(b))
                    .and_then(|b| parse_state(&b).ok());
                let Some((inst, upto)) = parsed else {
                    return DirWatermark::Unreadable;
                };
                if inst != instance {
                    saw_foreign = true;
                    continue;
                }
                upto
            }
        };
        min_upto = Some(min_upto.map_or(upto, |cur| cur.min(upto)));
    }
    match min_upto {
        Some(u) => DirWatermark::Upto(u),
        None if saw_foreign => DirWatermark::ForeignInstance,
        None => DirWatermark::Unreadable,
    }
}

fn legacy_applied_upto(dir: &Path, instance: u64) -> DirWatermark {
    let parsed = fs::read(dir.join(format!("state.{JOURNAL_DOMAIN}.mws")))
        .ok()
        .and_then(|file| mw_save::decode_state(&file).ok())
        .and_then(|payload| parse_state(&payload).ok());
    match parsed {
        None => DirWatermark::Unreadable,
        Some((inst, upto)) if inst == instance => DirWatermark::Upto(upto),
        Some(_) => DirWatermark::ForeignInstance,
    }
}

impl super::HandoffLog {
    /// 记录开服重放耗时与处理条数并刷新只读指标快照。
    pub(in crate::authority) fn record_startup_replay(
        &mut self,
        elapsed_us: u64,
        replayed_ops: usize,
    ) {
        self.startup_replay_us = elapsed_us;
        self.startup_replayed_ops = replayed_ops;
        self.refresh_metrics();
    }

    /// 在确认检查点落盘后按可恢复代与备份保护水位自动回收封口段。
    pub(in crate::authority) fn prune_after_checkpoint(&mut self, dir: &Path) {
        if self.retention.auto_prune {
            if let Some(w) = safe_watermark(dir, self.journal.instance(), self.retention) {
                self.last_safe_watermark = Some(w);
                if let Err(e) = self.journal.prune_upto(w) {
                    eprintln!("mw-network: journal prune skipped at {w}: {e}");
                }
            }
        }
        self.refresh_metrics();
    }

    /// 把当前日志统计与回收/重放数据写入共享快照。
    pub(super) fn refresh_metrics(&self) {
        if let Ok(mut slot) = self.metrics.lock() {
            *slot = JournalMetricsSnapshot::from_journal(
                self.journal.metrics(),
                self.last_safe_watermark,
                self.startup_replay_us,
                self.startup_replayed_ops,
            );
        }
    }

    /// 供 `AuthorityService` 跨线程读取的只读指标句柄。
    pub(in crate::authority) fn metrics_handle(
        &self,
    ) -> std::sync::Arc<std::sync::Mutex<JournalMetricsSnapshot>> {
        std::sync::Arc::clone(&self.metrics)
    }
}

/// 读 `authority-journal` 域，返回 `(实例号, applied_upto)`。
pub(in crate::authority) fn parse_state(bytes: &[u8]) -> anyhow::Result<(u64, u64)> {
    if bytes.len() != 24 {
        anyhow::bail!("authority-journal domain has {} bytes", bytes.len());
    }
    let n = |i: usize| u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap());
    Ok((n(0), n(2)))
}

/// 存档里交接日志域记录的“已应用到”序号；没有该域为 0。
/// 实例与日志目录不符且日志里有记录时返回 [`super::JournalUnusable`]；空日志没有可重放的，按 0 算。
pub(in crate::authority) fn applied_upto(
    store: &mut dyn mw_save::StateStore,
    handoff: &super::HandoffLog,
) -> anyhow::Result<u64> {
    Ok(match store.read_state(JOURNAL_DOMAIN)? {
        Some(bytes) => {
            let (instance, upto) = parse_state(&bytes)?;
            if instance == handoff.journal().instance() {
                upto
            } else if handoff.journal().last_seq() == 0 {
                0
            } else {
                return Err(anyhow::anyhow!(
                    "authority-journal instance does not match the journal directory"
                )
                .context(super::JournalUnusable));
            }
        }
        None => 0,
    })
}
