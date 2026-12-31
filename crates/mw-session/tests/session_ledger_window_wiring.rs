//! 联机会话账本、窗口、限流、版本增量日志与编解码接线集成测试。
use mw_session::{
    digest, Admit, Config, FullReason, LedgerConfig, OpId, OpTable, PlayerId, PlayerRateLimiter,
    RateConfig, RateKind, ReceiptLedger, ResumePlan, Server, SessionError,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

fn make_active_server(cfg: Config, ledger: Arc<ReceiptLedger>, rank: u8, p: PlayerId) -> Server {
    let mut srv = Server::with_ledger(cfg, ledger, rank);
    srv.secure_verified(p);
    srv.authenticated(p, 77).unwrap();
    srv
}

fn counter_clock() -> u64 {
    static TICK: AtomicU64 = AtomicU64::new(100);
    TICK.fetch_add(10, Ordering::Relaxed)
}

#[test]
fn server_with_ledger_tracks_stats_and_eviction_across_restore_in() {
    let ledger = ReceiptLedger::new(LedgerConfig {
        per_player: 120,
        total: 200,
        entry_overhead: 16,
    });
    let cfg = Config {
        window: 8,
        suspend_ms: 5_000,
        log_cap: 8,
    };
    let (p1, p2) = (PlayerId(1), PlayerId(2));
    let mut srv = make_active_server(cfg, Arc::clone(&ledger), 1, p1);
    srv.secure_verified(p2);
    srv.authenticated(p2, 88).unwrap();

    let body: Arc<[u8]> = Arc::from(vec![0xAB; 32]);
    let (d1, d2) = (digest(b"op1"), digest(b"op2"));
    assert_eq!(srv.submit(p1, OpId(1), d1), Ok(Admit::New));
    srv.commit_shared(p1, OpId(1), b"h1".to_vec(), Arc::clone(&body))
        .unwrap();
    assert_eq!(srv.submit(p2, OpId(1), d2), Ok(Admit::New));
    srv.commit_shared(p2, OpId(1), b"h2".to_vec(), Arc::clone(&body))
        .unwrap();

    match srv.submit(p1, OpId(1), d1) {
        Ok(Admit::Replay(r)) => {
            assert_eq!(r.head(), b"h1");
            assert_eq!(r.body().as_ref(), body.as_ref());
        }
        other => panic!("expected replay, got {other:?}"),
    }

    let stats = ledger.stats();
    assert_eq!(
        (stats.inserts, stats.shares, stats.hits, stats.stale),
        (2, 1, 1, 0)
    );
    // p1: 16 + 2 + 32 = 50, p2: 16 + 2 + 32 = 50, global shares 32-byte body once => 68
    assert_eq!((stats.max_player_bytes, stats.bytes), (50, 68));
    assert_eq!(
        (
            ledger.total_bytes(),
            ledger.player_bytes(p1),
            ledger.shared_hits()
        ),
        (68, 50, 1)
    );

    let saved = srv.operations().to_bytes();
    let tight = ReceiptLedger::new(LedgerConfig {
        per_player: 40,
        total: 40,
        entry_overhead: 16,
    });
    let mut restored = Server::restore_in(cfg, &saved, Arc::clone(&tight), 1).unwrap();
    restored.secure_verified(p1);
    restored.authenticated(p1, 99).unwrap();
    assert_eq!(
        restored.submit(p1, OpId(1), d1),
        Ok(Admit::Stale { floor: OpId(2) })
    );
    assert!(tight.evictions() >= 2);
    assert_eq!((tight.stats().stale, tight.total_bytes()), (1, 0));
}

#[test]
fn ledger_with_clock_counts_locks_without_counting_stats_reads() {
    let ledger = ReceiptLedger::with_clock(LedgerConfig::default(), counter_clock);
    let mut table = OpTable::with_ledger(4, Arc::clone(&ledger), 0);
    let s0 = ledger.stats();
    assert_eq!(s0.locks, 1); // register
    assert_eq!(ledger.stats().locks, s0.locks);

    let p = PlayerId(5);
    assert_eq!(table.admit(p, OpId(1), digest(b"a")), Admit::New);
    table.commit(p, OpId(1), b"ok".to_vec()).unwrap();
    let s2 = ledger.stats();
    assert!(s2.locks > s0.locks);
    assert_eq!((s2.contended, s2.wait_ns, s2.inserts), (0, 0, 1));
    assert_eq!(s2.bytes, LedgerConfig::default().entry_overhead + 2);
}

#[test]
fn rate_limiter_window_boundaries_zero_cap_rewind_and_forget() {
    let cfg = RateConfig {
        chat_max: 2,
        chat_window_ms: 1_000,
        cmd_max: 0,
        cmd_window_ms: 0,
    };
    let mut rl = PlayerRateLimiter::new(cfg);
    assert_eq!(rl.config(), cfg);

    let a = PlayerId(1);
    let b = PlayerId(2);
    // Zero cap always rejects with at least 1ms retry hint.
    assert_eq!(rl.check(a, RateKind::Command, 100), Err(1));
    assert_eq!(rl.check(a, RateKind::Chat, 1_000), Ok(()));
    assert_eq!(rl.check(a, RateKind::Chat, 1_200), Ok(()));
    // One millisecond before window expiry still rejects with exact retry_after.
    assert_eq!(rl.check(a, RateKind::Chat, 1_999), Err(1));
    // Clock rewind does not bypass quota or panic.
    assert_eq!(rl.check(a, RateKind::Chat, 500), Err(1_000));
    // Exactly at window boundary, oldest slot expires.
    assert_eq!(rl.check(a, RateKind::Chat, 2_000), Ok(()));
    // Player isolation and forget().
    assert_eq!(rl.check(b, RateKind::Chat, 2_000), Ok(()));
    rl.forget(a);
    assert_eq!(rl.check(a, RateKind::Chat, 2_001), Ok(()));
    assert_eq!(rl.check(a, RateKind::Chat, 2_001), Ok(()));
    assert_eq!(rl.check(a, RateKind::Chat, u64::MAX), Ok(()));
}

#[test]
fn version_log_wiring_through_server_resume_and_error_guards() {
    let cfg = Config {
        window: 8,
        suspend_ms: 1_000,
        log_cap: 3,
    };
    let p = PlayerId(42);
    let mut srv = make_active_server(cfg, ReceiptLedger::new(LedgerConfig::default()), 0, p);
    srv.world_advanced(1, 100);
    srv.world_advanced(2, 200);
    // Duplicate/older version records must be ignored.
    srv.world_advanced(2, 999);
    srv.world_advanced(1, 999);
    srv.world_advanced(3, 300);

    srv.disconnected(p, 500);
    assert_eq!(
        srv.resume(p, 999, 3, 600, 1_000),
        Err(SessionError::BadToken)
    );
    assert_eq!(
        srv.resume(p, 77, 3, 499, 1_000),
        Err(SessionError::TimeReversed)
    );

    // Exact head -> UpToDate.
    assert_eq!(srv.resume(p, 77, 3, 600, 100), Ok(ResumePlan::UpToDate));
    // Exact budget for v1->v3 (200 + 300 = 500) -> Deltas.
    srv.disconnected(p, 700);
    assert_eq!(
        srv.resume(p, 77, 1, 800, 500),
        Ok(ResumePlan::Deltas { from: 1, to: 3 })
    );
    // One byte under budget -> SnapshotSmaller.
    srv.disconnected(p, 900);
    assert_eq!(
        srv.resume(p, 77, 1, 1_000, 499),
        Ok(ResumePlan::Full {
            version: 3,
            reason: FullReason::SnapshotSmaller
        })
    );
    // From future -> FromFuture.
    srv.disconnected(p, 1_100);
    assert_eq!(
        srv.resume(p, 77, 4, 1_200, 1_000),
        Ok(ResumePlan::Full {
            version: 3,
            reason: FullReason::FromFuture
        })
    );
    // Advance past log_cap -> TooOld.
    srv.world_advanced(4, 100);
    srv.disconnected(p, 1_300);
    assert_eq!(
        srv.resume(p, 77, 0, 1_400, 10_000),
        Ok(ResumePlan::Full {
            version: 4,
            reason: FullReason::TooOld
        })
    );
}

#[test]
fn ops_window_sparse_out_of_order_and_codec_canonical_roundtrip() {
    let mut t1 = OpTable::new(3);
    let mut t2 = OpTable::new(3);
    let p1 = PlayerId(1);
    let p2 = PlayerId(2);

    // Insert players/ops in opposite orders; canonical encoding must match.
    for (p, ops) in [(p1, [10u64, 3, 20]), (p2, [5u64, 2, 7])] {
        for op in ops {
            let d = digest(&op.to_le_bytes());
            assert_eq!(t1.admit(p, OpId(op), d), Admit::New);
        }
        for op in ops {
            t1.commit(p, OpId(op), op.to_le_bytes().to_vec()).unwrap();
        }
    }
    for (p, ops) in [(p2, [2u64, 5, 7]), (p1, [3u64, 10, 20])] {
        for op in ops {
            let d = digest(&op.to_le_bytes());
            assert_eq!(t2.admit(p, OpId(op), d), Admit::New);
            t2.commit(p, OpId(op), op.to_le_bytes().to_vec()).unwrap();
        }
    }

    let b1 = t1.to_bytes();
    let b2 = t2.to_bytes();
    assert_eq!(b1, b2);

    // Late commit <= oldest when window is full retires without evicting newer entries.
    assert_eq!(t1.admit(p1, OpId(1), digest(b"late")), Admit::New);
    t1.commit(p1, OpId(1), b"late".to_vec()).unwrap();
    assert_eq!((t1.floor(p1), t1.high_water(p1)), (OpId(2), OpId(20)));
    let d3 = digest(&3u64.to_le_bytes());
    assert!(t1.receipt(p1, OpId(3), d3).is_some());
    assert!(t1.receipt(p1, OpId(3), digest(b"wrong")).is_none());

    // u64::MAX boundary op stays queryable and round-trips.
    let d_max = digest(b"max");
    assert_eq!(t1.admit(p2, OpId(u64::MAX), d_max), Admit::New);
    t1.commit(p2, OpId(u64::MAX), b"max".to_vec()).unwrap();
    let rt = OpTable::from_bytes(&t1.to_bytes(), 3).unwrap();
    assert_eq!(rt.high_water(p2), OpId(u64::MAX));
    assert_eq!(
        rt.receipt(p2, OpId(u64::MAX), d_max).unwrap().head(),
        b"max"
    );

    // Malformed codec inputs.
    let mut bad_order = b1.clone();
    bad_order[9..17].copy_from_slice(&99u64.to_le_bytes());
    let mut trailing = b1.clone();
    trailing.push(0);
    let mut empty_hist = vec![1u8];
    for v in [1u64, 1, 0, 0] {
        empty_hist.extend(v.to_le_bytes());
    }
    for (bytes, reason) in [
        (&[][..], "truncated"),
        (&[2][..], "unsupported version"),
        (&bad_order[..], "player order"),
        (&trailing[..], "trailing bytes"),
        (&empty_hist[..], "empty history"),
    ] {
        assert_eq!(
            OpTable::from_bytes(bytes, 3).unwrap_err(),
            SessionError::BadBytes(reason)
        );
    }
}

#[test]
fn codec_omits_aborted_players_and_preserves_ack_only_floor() {
    let mut table = OpTable::new(4);
    let aborted = PlayerId(1);
    let acked = PlayerId(2);
    let shared_p = PlayerId(3);

    assert_eq!(table.admit(aborted, OpId(1), digest(b"x")), Admit::New);
    table.abort(aborted, OpId(1));

    table.ack(acked, OpId(42));

    let body: Arc<[u8]> = Arc::from(b"shared-body".to_vec());
    let d = digest(b"s");
    assert_eq!(table.admit(shared_p, OpId(5), d), Admit::New);
    table
        .commit_shared(shared_p, OpId(5), b"hd:".to_vec(), body)
        .unwrap();

    let bytes = table.to_bytes();
    let restored = OpTable::from_bytes(&bytes, 4).unwrap();
    assert_eq!(restored.floor(aborted), OpId(1));
    assert_eq!(restored.high_water(aborted), OpId(0));
    assert_eq!(restored.floor(acked), OpId(43));
    assert_eq!(
        restored.receipt(shared_p, OpId(5), d).unwrap().to_bytes(),
        b"hd:shared-body"
    );
    assert_eq!(restored.to_bytes(), bytes);
}
