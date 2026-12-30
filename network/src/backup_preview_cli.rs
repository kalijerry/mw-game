//! Standalone backup rotation preview for operator-supplied metadata.

use crate::USAGE;
use anyhow::{ensure, Context, Result};
use mw_cheats::server_ops::{
    plan_backup_rotation, BackupRecord, BackupRotationPolicy, EvictionReason,
};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeSet;
use std::io::{self, Write};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    max_count: usize,
    max_total_bytes: u64,
    backups: Vec<InventoryRecord>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InventoryRecord {
    id: String,
    created_tick: u64,
    size_bytes: u64,
    #[serde(default)]
    pinned: bool,
}

pub(super) fn preview(args: &[String]) -> Result<()> {
    ensure!(args.is_empty(), "{USAGE}");
    let inventory: Inventory =
        serde_json::from_reader(io::stdin().lock()).context("read backup preview JSON")?;
    let inventory_bytes = validate_inventory(&inventory.backups)?;
    let policy = BackupRotationPolicy {
        max_count: inventory.max_count,
        max_total_bytes: inventory.max_total_bytes,
    };
    let records: Vec<_> = inventory
        .backups
        .into_iter()
        .map(|record| BackupRecord {
            id: record.id,
            created_tick: record.created_tick,
            size_bytes: record.size_bytes,
            pinned: record.pinned,
        })
        .collect();
    let plan = plan_backup_rotation(&records, policy);
    let candidates: Vec<_> = plan
        .delete
        .into_iter()
        .map(|entry| {
            let reason = match entry.reason {
                EvictionReason::OverMaxCount => "over_max_count",
                EvictionReason::OverTotalBytes => "over_total_bytes",
            };
            json!({"id": entry.id, "reason": reason})
        })
        .collect();
    let result = json!({
        "max_count": policy.max_count,
        "max_total_bytes": policy.max_total_bytes,
        "inventory_bytes": inventory_bytes,
        "retained_bytes": plan.retained_bytes,
        "over_max_count": plan.keep_ids.len() > policy.max_count,
        "over_total_bytes": plan.retained_bytes > policy.max_total_bytes,
        "keep_ids": plan.keep_ids,
        "eviction_candidates": candidates,
    });

    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, &result).context("write backup preview JSON")?;
    writeln!(stdout)?;
    Ok(())
}

fn validate_inventory(backups: &[InventoryRecord]) -> Result<u64> {
    let mut ids = BTreeSet::new();
    let mut inventory_bytes = 0_u64;
    for record in backups {
        ensure!(!record.id.trim().is_empty(), "backup ID is empty");
        ensure!(
            ids.insert(record.id.as_str()),
            "duplicate backup ID {:?}",
            record.id,
        );
        inventory_bytes = inventory_bytes
            .checked_add(record.size_bytes)
            .context("backup inventory size exceeds u64 bytes")?;
    }
    Ok(inventory_bytes)
}
