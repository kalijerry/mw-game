//! Retention pruning, metrics reporting, and mid-prune crash recovery tests.

mod common;
use common::{rec, Scratch};
use mw_journal::{Config, Journal};
use std::fs;

const CFG: Config = Config { segment_cap: 512 };

#[test]
fn prune_upto_reclaims_oldest_sealed_segments_and_updates_metrics() {
    let dir = Scratch::new();
    let mut j = Journal::open_with(dir.path(), 42, CFG).unwrap();

    for i in 1..=10 {
        assert_eq!(j.append(&rec(i, 160)).unwrap(), i);
    }
    j.sync().unwrap();

    let before = j.metrics();
    assert!(before.sealed_segments >= 3, "{before:?}");
    assert_eq!(before.oldest_seq, Some(1));
    assert_eq!(before.pruned_segments, 0);
    assert_eq!(before.pruned_bytes, 0);
    assert_eq!(before.next_seq, 11);

    let cut = j.segments()[1].last_seq.unwrap();
    let expected_bytes = j.segments()[0].bytes + j.segments()[1].bytes;
    let report = j.prune_upto(cut).unwrap();
    assert_eq!(report.removed_segments, 2);
    assert_eq!(report.removed_bytes, expected_bytes);

    let after = j.metrics();
    assert_eq!(after.pruned_segments, 2);
    assert_eq!(after.pruned_bytes, expected_bytes);
    assert_eq!(after.sealed_segments, before.sealed_segments - 2);
    assert_eq!(after.total_bytes, before.total_bytes - expected_bytes);
    assert_eq!(after.oldest_seq, Some(cut + 1));

    // Active segment is never pruned even when safe_upto exceeds last_seq.
    let active = j.segments().last().unwrap().clone();
    let final_report = j.prune_upto(u64::MAX).unwrap();
    assert_eq!(final_report.removed_segments, after.sealed_segments);
    assert_eq!(j.segments(), &[active]);
    assert_eq!(j.metrics().sealed_segments, 0);
}

#[test]
fn mid_prune_crash_leaves_remaining_segments_contiguous_and_readable() {
    let dir = Scratch::new();
    let mut j = Journal::open_with(dir.path(), 7, CFG).unwrap();
    for i in 1..=8 {
        j.append(&rec(i, 160)).unwrap();
    }
    j.sync().unwrap();
    assert!(j.segments().len() >= 4);
    let first = j.segments()[0].clone();
    let second_first_seq = j.segments()[1].first_seq;
    drop(j);

    // Simulate a crash right after deleting the oldest segment file.
    fs::remove_file(&first.path).unwrap();

    let mut reopened = Journal::open_with(dir.path(), 7, CFG).unwrap();
    assert_eq!(reopened.metrics().oldest_seq, Some(second_first_seq));
    let seen: Vec<u64> = reopened
        .scan(second_first_seq - 1)
        .map(|r| r.unwrap().seq)
        .collect();
    let want: Vec<u64> = (second_first_seq..=8).collect();
    assert_eq!(seen, want);

    let more = reopened
        .prune_upto(reopened.segments()[0].last_seq.unwrap())
        .unwrap();
    assert_eq!(more.removed_segments, 1);
    assert_eq!(reopened.append(&rec(9, 160)).unwrap(), 9);
}

#[test]
fn prune_rejects_non_contiguous_or_active_segments() {
    let dir = Scratch::new();
    let mut j = Journal::open_with(dir.path(), 9, CFG).unwrap();
    for i in 1..=6 {
        j.append(&rec(i, 160)).unwrap();
    }
    j.sync().unwrap();
    assert!(j.segments().len() >= 3);
    let second = j.segments()[1].clone();
    assert!(j.prune(&[second]).is_err());
    let active = j.segments().last().unwrap().clone();
    assert!(j.prune(&[active]).is_err());
}
