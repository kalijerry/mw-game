//! Standalone backup rotation preview for operator-supplied metadata.

use crate::USAGE;
use anyhow::{ensure, Context, Result};
use mw_cheats::server_ops::{
    plan_backup_rotation, BackupRecord, BackupRotationPolicy, EvictionReason,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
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
    reported_issue: Option<ReportedIssue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ReportedIssue {
    Missing,
    Incomplete,
    Corrupt,
}

pub(super) fn preview(args: &[String]) -> Result<()> {
    ensure!(args.is_empty(), "{USAGE}");
    let inventory: Inventory =
        serde_json::from_reader(io::stdin().lock()).context("read backup preview JSON")?;
    let (inventory_by_id, inventory_bytes) = validate_inventory(&inventory.backups)?;
    let policy = BackupRotationPolicy {
        max_count: inventory.max_count,
        max_total_bytes: inventory.max_total_bytes,
    };
    let records: Vec<_> = inventory
        .backups
        .iter()
        .map(|record| BackupRecord {
            id: record.id.clone(),
            created_tick: record.created_tick,
            size_bytes: record.size_bytes,
            pinned: record.pinned,
        })
        .collect();
    let plan = plan_backup_rotation(&records, policy);
    let retention_decisions: Vec<_> = plan
        .keep_ids
        .iter()
        .map(|id| {
            let (reason, reason_detail) = if inventory_by_id[id.as_str()].pinned {
                (
                    "pinned",
                    "This backup is pinned and stays even if limits are exceeded.",
                )
            } else {
                (
                    "within_limits",
                    "This backup fit the retention limits when considered newest first.",
                )
            };
            json!({"id": id, "reason": reason, "reason_detail": reason_detail})
        })
        .collect();
    let candidates: Vec<_> = plan
        .delete
        .into_iter()
        .map(|entry| {
            let (reason, reason_detail) = match entry.reason {
                EvictionReason::OverMaxCount => (
                    "over_max_count",
                    "No retention slot was available when this backup was considered.",
                ),
                EvictionReason::OverTotalBytes => (
                    "over_total_bytes",
                    "Adding this backup would exceed the total byte budget.",
                ),
            };
            json!({"id": entry.id, "reason": reason, "reason_detail": reason_detail})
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
        "retention_decisions": retention_decisions,
        "eviction_candidates": candidates,
        "inventory_anomalies": inventory_anomalies(&inventory_by_id),
        "recovery_status": "not_verified",
    });

    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, &result).context("write backup preview JSON")?;
    writeln!(stdout)?;
    Ok(())
}

fn validate_inventory(
    backups: &[InventoryRecord],
) -> Result<(BTreeMap<&str, &InventoryRecord>, u64)> {
    let mut inventory_by_id = BTreeMap::new();
    let mut inventory_bytes = 0_u64;
    for record in backups {
        ensure!(!record.id.trim().is_empty(), "backup ID is empty");
        ensure!(
            inventory_by_id.insert(record.id.as_str(), record).is_none(),
            "duplicate backup ID {:?}",
            record.id,
        );
        inventory_bytes = inventory_bytes
            .checked_add(record.size_bytes)
            .context("backup inventory size exceeds u64 bytes")?;
    }
    Ok((inventory_by_id, inventory_bytes))
}

fn inventory_anomalies(inventory_by_id: &BTreeMap<&str, &InventoryRecord>) -> Vec<Value> {
    let mut anomalies = Vec::new();
    for record in inventory_by_id.values() {
        if record.size_bytes == 0 {
            anomalies.push(json!({
                "id": record.id,
                "source": "size_bytes",
                "reason": "zero_bytes",
                "reason_detail": "The inventory lists this backup as zero bytes.",
            }));
        }
        if let Some(issue) = &record.reported_issue {
            let (reason, reason_detail) = match issue {
                ReportedIssue::Missing => (
                    "missing",
                    "The operator reports this backup is missing.",
                ),
                ReportedIssue::Incomplete => (
                    "incomplete",
                    "The operator reports this backup is incomplete.",
                ),
                ReportedIssue::Corrupt => (
                    "corrupt",
                    "The operator reports this backup is corrupt.",
                ),
            };
            anomalies.push(json!({
                "id": record.id,
                "source": "reported_issue",
                "reason": reason,
                "reason_detail": reason_detail,
            }));
        }
    }
    anomalies
}
