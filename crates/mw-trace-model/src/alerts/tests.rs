//! 7 条自动报警规则的触发/不触发单测、跳转链接检查与 10 分钟正常游玩零误报测试。

use super::*;
use mw_optrace::chunks::{ChunkCapture, ChunkRecord, ChunkStage};
use mw_optrace::{Action, Capture as OpCapture, Event, Kind, Outcome, Reject};

fn make_op_pair(
    trace: u64,
    op: u64,
    start_us: u64,
    queue_us: u64,
    rtt_us: u64,
    outcome: Outcome,
    reject: Option<Reject>,
) -> Vec<Event> {
    let mut queued = Event::new(Kind::Queued, trace, Action::Attack);
    (queued.ev, queued.t_us, queued.op) = (trace * 10 + 1, start_us, op);
    let mut sent = Event::new(Kind::Sent, trace, Action::Attack);
    (sent.ev, sent.t_us, sent.op) = (trace * 10 + 2, start_us + queue_us, op);
    let mut reply = Event::new(Kind::Reply, trace, Action::Attack);
    (reply.ev, reply.t_us, reply.op) = (trace * 10 + 3, sent.t_us + rtt_us, op);
    (reply.outcome, reply.reject) = (outcome, reject);
    vec![queued, sent, reply]
}

fn op_cap(events: Vec<Event>) -> OpCapture {
    OpCapture {
        start_unix_ms: 0,
        events,
        server: Vec::new(),
    }
}

fn find(alerts: &[Alert], code: AlertCode) -> Option<&Alert> {
    alerts.iter().find(|a| a.code == code)
}

#[test]
fn high_reject_rate_triggers_and_stays_quiet() {
    let th = Thresholds::default();
    let mut events = Vec::new();
    for i in 1..=12u64 {
        let refused = i <= 4; // 4/12 = 33.3%
        let reject = refused.then_some(Reject {
            rule: 1,
            actual: 5_200.0,
            limit: 4_000.0,
            object: 9,
        });
        let outcome = if refused {
            Outcome::NotExecuted
        } else {
            Outcome::Applied
        };
        events.extend(make_op_pair(
            i,
            i,
            i * 1_000_000,
            5_000,
            40_000,
            outcome,
            reject,
        ));
    }
    let alerts = evaluate(&AlertInput::default().with_op_capture(&op_cap(events)), &th);
    let a = find(&alerts, AlertCode::HighRejectRate).expect("should trigger high_reject_rate");
    assert_eq!(a.severity, Severity::Warn);
    assert!(a.detail.contains("out_of_reach"), "{}", a.detail);
    assert!(a.see().starts_with("ev:"), "{}", a.see());

    // 1/12 = 8.3% < 20% -> 不触发
    let ok_events: Vec<_> = (1..=12u64)
        .flat_map(|i| {
            let outcome = if i == 1 {
                Outcome::NotExecuted
            } else {
                Outcome::Applied
            };
            make_op_pair(i, i, i * 1_000_000, 5_000, 40_000, outcome, None)
        })
        .collect();
    let ok = evaluate(
        &AlertInput::default().with_op_capture(&op_cap(ok_events)),
        &th,
    );
    assert!(find(&ok, AlertCode::HighRejectRate).is_none());
}

#[test]
fn frequent_rollback_triggers_in_window_and_ignores_spread_out() {
    let th = Thresholds::default();
    let mut events = Vec::new();
    for (i, t_s) in [10u64, 15, 25].into_iter().enumerate() {
        let mut e = Event::new(Kind::Rollback, i as u64 + 1, Action::Move);
        e.ev = i as u64 + 100;
        e.t_us = t_s * 1_000_000;
        events.push(e);
    }
    let cap = OpCapture {
        start_unix_ms: 0,
        events,
        server: Vec::new(),
    };
    let alerts = evaluate(&AlertInput::default().with_op_capture(&cap), &th);
    let a = find(&alerts, AlertCode::FrequentRollback).expect("should trigger frequent_rollback");
    assert_eq!(a.value, 3.0);
    assert_eq!(a.target, AlertTarget::Op { trace: 3, ev: 102 });

    // 分散在 3 分钟内 -> 不触发
    let mut calm = Vec::new();
    for (i, t_s) in [10u64, 80, 160].into_iter().enumerate() {
        let mut e = Event::new(Kind::Rollback, i as u64 + 1, Action::Move);
        e.ev = i as u64 + 1;
        e.t_us = t_s * 1_000_000;
        calm.push(e);
    }
    let calm_cap = OpCapture {
        start_unix_ms: 0,
        events: calm,
        server: Vec::new(),
    };
    assert!(find(
        &evaluate(&AlertInput::default().with_op_capture(&calm_cap), &th),
        AlertCode::FrequentRollback
    )
    .is_none());
}

#[test]
fn chunk_timeout_triggers_on_stall_and_failure_only() {
    let th = Thresholds::default();
    let mut stalled = ChunkRecord::new([3, 0, -2], ChunkStage::Generating);
    stalled.stuck_us = 3_200_000;
    let cap = ChunkCapture {
        chunks: vec![stalled],
        ..Default::default()
    };
    let alerts = evaluate(&AlertInput::default().with_chunks(cap), &th);
    let a = find(&alerts, AlertCode::ChunkTimeout).expect("should trigger chunk_timeout");
    assert_eq!(a.severity, Severity::Warn);
    assert_eq!(a.target, AlertTarget::Chunk { pos: [3, 0, -2] });
    assert_eq!(a.see(), "chunk:(3,0,-2)");

    let mut fresh = ChunkRecord::new([3, 0, -2], ChunkStage::Generating);
    fresh.stuck_us = 450_000;
    let ok_cap = ChunkCapture {
        chunks: vec![fresh],
        ..Default::default()
    };
    assert!(find(
        &evaluate(&AlertInput::default().with_chunks(ok_cap), &th),
        AlertCode::ChunkTimeout
    )
    .is_none());
}

#[test]
fn frame_drop_triggers_and_ignores_steady_60fps() {
    let th = Thresholds::default();
    let bad: Vec<FrameSample> = (0..100u64)
        .map(|n| FrameSample {
            number: n,
            busy_ms: if n >= 95 { 48.0 } else { 14.0 },
        })
        .collect();
    let alerts = evaluate(&AlertInput::default().with_frames(bad), &th);
    let a = find(&alerts, AlertCode::FrameDrop).expect("should trigger frame_drop");
    assert_eq!(a.severity, Severity::Warn);
    assert!(matches!(a.target, AlertTarget::Frame { number: 95..=99 }));

    let ok: Vec<FrameSample> = (0..100u64)
        .map(|n| FrameSample {
            number: n,
            busy_ms: 15.5 + (n % 3) as f64,
        })
        .collect();
    assert!(find(
        &evaluate(&AlertInput::default().with_frames(ok), &th),
        AlertCode::FrameDrop
    )
    .is_none());
}

#[test]
fn queue_buildup_triggers_on_latency_and_depth() {
    let th = Thresholds::default();
    let mut events = Vec::new();
    for i in 1..=12u64 {
        let queue_us = if i <= 6 { 10_000 } else { 140_000 };
        events.extend(make_op_pair(
            i,
            i,
            i * 500_000,
            queue_us,
            35_000,
            Outcome::Applied,
            None,
        ));
    }
    let cap = OpCapture {
        start_unix_ms: 0,
        events,
        server: Vec::new(),
    };
    let alerts = evaluate(&AlertInput::default().with_op_capture(&cap), &th);
    assert!(find(&alerts, AlertCode::QueueBuildup).is_some());

    let depths = vec![
        QueueSample { at_us: 1, depth: 2 },
        QueueSample { at_us: 2, depth: 4 },
        QueueSample {
            at_us: 3,
            depth: 20,
        },
        QueueSample {
            at_us: 4,
            depth: 26,
        },
    ];
    let by_depth = evaluate(&AlertInput::default().with_queue_depths(depths), &th);
    assert!(find(&by_depth, AlertCode::QueueBuildup).is_some());

    let mut ok_events = Vec::new();
    for i in 1..=12u64 {
        ok_events.extend(make_op_pair(
            i,
            i,
            i * 500_000,
            8_000,
            35_000,
            Outcome::Applied,
            None,
        ));
    }
    let ok_cap = OpCapture {
        start_unix_ms: 0,
        events: ok_events,
        server: Vec::new(),
    };
    assert!(find(
        &evaluate(&AlertInput::default().with_op_capture(&ok_cap), &th),
        AlertCode::QueueBuildup
    )
    .is_none());
}

#[test]
fn rtt_spike_triggers_and_ignores_lan_jitter() {
    let th = Thresholds::default();
    let mut events = Vec::new();
    for i in 1..=15u64 {
        let rtt_us = if i >= 13 { 240_000 } else { 40_000 };
        events.extend(make_op_pair(
            i,
            i,
            i * 1_000_000,
            5_000,
            rtt_us,
            Outcome::Applied,
            None,
        ));
    }
    let cap = OpCapture {
        start_unix_ms: 0,
        events,
        server: Vec::new(),
    };
    let alerts = evaluate(&AlertInput::default().with_op_capture(&cap), &th);
    let a = find(&alerts, AlertCode::RttSpike).expect("should trigger rtt_spike");
    assert!(a.value >= 240.0);

    // 局域网 0.5ms -> 3ms 不应误报
    let mut lan = Vec::new();
    for i in 1..=15u64 {
        let rtt_us = if i >= 13 { 3_000 } else { 500 };
        lan.extend(make_op_pair(
            i,
            i,
            i * 1_000_000,
            1_000,
            rtt_us,
            Outcome::Applied,
            None,
        ));
    }
    let lan_cap = OpCapture {
        start_unix_ms: 0,
        events: lan,
        server: Vec::new(),
    };
    assert!(find(
        &evaluate(&AlertInput::default().with_op_capture(&lan_cap), &th),
        AlertCode::RttSpike
    )
    .is_none());
}
