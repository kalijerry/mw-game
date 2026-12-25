//! 命令回执账本单元测试：淘汰顺序、退休水位、编解码一致性与微基准。

use super::*;
use std::time::Instant;

fn make_cmd(player: u64, op: u64, expected_revision: u64, tag: u8) -> RawCmd {
    RawCmd {
        player,
        op,
        expected_revision,
        target: "base:test".into(),
        payload: vec![tag],
    }
}

fn make_receipt(revision: u64) -> Receipt {
    Receipt {
        revision,
        output: revision.to_le_bytes().to_vec(),
    }
}

fn assert_counts_match(log: &CommandLog) {
    let mut actual: BTreeMap<u64, usize> = BTreeMap::new();
    for &(player, _) in log.entries.keys() {
        *actual.entry(player).or_insert(0) += 1;
    }
    assert_eq!(log.counts, actual, "counts 必须与 entries 实际表项恒等");
}

#[test]
fn eviction_order_and_retired_floor_follow_op_order() {
    let mut log = CommandLog::default();
    let limit = MAX_RECEIPTS_PER_PLAYER as u64;
    // 故意乱序插入，淘汰仍应按 op 升序移除最小编号。
    for i in (0..limit).rev() {
        log.record(&make_cmd(7, i * 2, i, 1), make_receipt(i));
    }
    assert_eq!(log.entries.len(), MAX_RECEIPTS_PER_PLAYER);
    assert!(log.retired.is_empty());
    assert_counts_match(&log);

    // 覆盖已有键不应触发淘汰或改变计数。
    let dup = make_cmd(7, 0, 0, 1);
    log.record(&dup, make_receipt(999));
    assert_eq!(log.entries.len(), MAX_RECEIPTS_PER_PLAYER);
    assert!(log.retired.is_empty());
    assert_counts_match(&log);
    assert!(matches!(log.lookup(&dup), Lookup::Hit(r) if r.revision == 999));

    // 插入新键后应淘汰 op=0，退休水位推进到 0。
    log.record(&make_cmd(7, limit * 2, limit, 1), make_receipt(limit));
    assert_eq!(log.entries.len(), MAX_RECEIPTS_PER_PLAYER);
    assert_eq!(log.retired.get(&7), Some(&0));
    assert_counts_match(&log);
    assert!(matches!(log.lookup(&make_cmd(7, 0, 0, 1)), Lookup::Retired));
    assert!(matches!(
        log.lookup(&make_cmd(7, 2, 1, 1)),
        Lookup::Hit(_) | Lookup::Conflict
    ));

    // 插入更小的 op 也只按最小键淘汰，退休水位单调不减。
    log.record(&make_cmd(7, 1, 10, 2), make_receipt(10));
    assert_eq!(log.entries.len(), MAX_RECEIPTS_PER_PLAYER);
    assert_eq!(log.retired.get(&7), Some(&1));
    assert_counts_match(&log);
    assert!(matches!(
        log.lookup(&make_cmd(7, 1, 10, 2)),
        Lookup::Retired
    ));
}

#[test]
fn multi_player_isolation_and_codec_roundtrip() {
    let mut log = CommandLog::default();
    let limit = MAX_RECEIPTS_PER_PLAYER as u64;
    for i in 0..(limit + 5) {
        log.record(&make_cmd(1, i, i, 1), make_receipt(i));
    }
    for i in 0..10_u64 {
        log.record(&make_cmd(2, i, i, 2), make_receipt(i));
    }
    assert_eq!(log.entries.len(), MAX_RECEIPTS_PER_PLAYER + 10);
    assert_eq!(log.retired.get(&1), Some(&4));
    assert_eq!(log.retired.get(&2), None);

    let mut w = Writer::new();
    log.encode(&mut w);
    let bytes = w.finish();
    let mut r = Reader::new(&bytes);
    let decoded = CommandLog::decode(&mut r).unwrap();
    assert!(r.is_empty());
    assert_eq!(decoded.entries, log.entries);
    assert_eq!(decoded.counts, log.counts);
    assert_eq!(decoded.retired, log.retired);
    assert_counts_match(&decoded);

    // 读档后继续插入仍按各自玩家窗口准确淘汰。
    let mut after = decoded;
    after.record(&make_cmd(1, limit + 5, 0, 1), make_receipt(1));
    assert_eq!(after.retired.get(&1), Some(&5));
    assert_eq!(after.retired.get(&2), None);
    assert_counts_match(&after);
    assert!(matches!(
        after.lookup(&make_cmd(2, 0, 0, 2)),
        Lookup::Hit(_)
    ));
}

#[test]
fn decode_oversized_player_history_evicts_on_next_record() {
    let mut log = CommandLog::default();
    let extra = 3_u64;
    for i in 0..(MAX_RECEIPTS_PER_PLAYER as u64 + extra) {
        log.entries.insert(
            (42, i),
            Entry {
                target: "base:test".into(),
                payload: vec![1],
                expected_revision: Some(i),
                receipt: make_receipt(i),
            },
        );
    }
    let mut w = Writer::new();
    log.encode(&mut w);
    let bytes = w.finish();
    let mut r = Reader::new(&bytes);
    let mut decoded = CommandLog::decode(&mut r).unwrap();
    assert_counts_match(&decoded);
    decoded.record(&make_cmd(42, 10_000, 1, 1), make_receipt(1));
    assert_eq!(decoded.entries.len(), MAX_RECEIPTS_PER_PLAYER);
    assert_eq!(decoded.retired.get(&42), Some(&extra));
    assert_counts_match(&decoded);
}

#[test]
#[ignore = "手动测量 CommandLog::record 微基准"]
fn record_microbench() {
    const ITERS: u64 = 20_000;
    const ROUNDS: usize = 5;
    let mut samples_us = Vec::with_capacity(ROUNDS);
    let mut steady_us = Vec::with_capacity(ROUNDS);
    for round in 0..ROUNDS {
        let mut log = CommandLog::default();
        let t0 = Instant::now();
        for i in 0..MAX_RECEIPTS_PER_PLAYER as u64 {
            log.record(&make_cmd(1, i, i, round as u8), make_receipt(i));
        }
        let warm = t0.elapsed();
        let t1 = Instant::now();
        for i in MAX_RECEIPTS_PER_PLAYER as u64..(MAX_RECEIPTS_PER_PLAYER as u64 + ITERS) {
            log.record(&make_cmd(1, i, i, round as u8), make_receipt(i));
        }
        let steady = t1.elapsed();
        std::hint::black_box(&log.entries);
        samples_us.push((warm + steady).as_secs_f64() * 1e6);
        steady_us.push(steady.as_secs_f64() * 1e6);
    }
    samples_us.sort_by(f64::total_cmp);
    steady_us.sort_by(f64::total_cmp);
    let mid = ROUNDS / 2;
    println!(
        "CommandLog::record: fill+steady={} total_median={:.1}us steady_median={:.1}us steady_per_op={:.1}ns",
        MAX_RECEIPTS_PER_PLAYER as u64 + ITERS,
        samples_us[mid],
        steady_us[mid],
        steady_us[mid] * 1e3 / ITERS as f64
    );
}
