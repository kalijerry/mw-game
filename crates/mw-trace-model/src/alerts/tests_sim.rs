//! 10 分钟正常游玩零误报模拟测试与 `mw-diag/1` 文本输出验证。

use super::*;
use mw_optrace::chunks::{ChunkCapture, ChunkRecord, ChunkStage};
use mw_optrace::text::Header;
use mw_optrace::{Action, Capture as OpCapture, Event, Kind, Outcome, ServerOp};

fn op_events(
    trace: u64,
    op: u64,
    start_us: u64,
    queue_us: u64,
    rtt_us: u64,
    ok: bool,
) -> Vec<Event> {
    let mut queued = Event::new(Kind::Queued, trace, Action::Attack);
    (queued.ev, queued.t_us, queued.op) = (trace * 10 + 1, start_us, op);
    let mut sent = Event::new(Kind::Sent, trace, Action::Attack);
    (sent.ev, sent.t_us, sent.op) = (trace * 10 + 2, start_us + queue_us, op);
    let mut reply = Event::new(Kind::Reply, trace, Action::Attack);
    (reply.ev, reply.t_us, reply.op) = (trace * 10 + 3, sent.t_us + rtt_us, op);
    reply.outcome = if ok {
        Outcome::Applied
    } else {
        Outcome::NotExecuted
    };
    vec![queued, sent, reply]
}

#[test]
fn ten_minutes_normal_play_has_zero_false_positives() {
    let th = Thresholds::default();
    // 10 分钟 @ 60 FPS = 36_000 帧，含正常抖动和偶发单帧 28ms。
    let frames: Vec<FrameSample> = (0..36_000u64)
        .map(|n| FrameSample {
            number: n,
            busy_ms: if n % 1800 == 1799 {
                28.0
            } else {
                13.0 + (n % 7) as f64 * 0.8
            },
        })
        .collect();
    // 600 秒每秒 1 次操作，约 5% 正常冷却拒绝，RTT 在 30-75ms 波动，排队 2-12ms。
    let mut events = Vec::new();
    let mut server = Vec::new();
    for i in 1..=600u64 {
        let ok = i % 20 != 0;
        let queue_us = 2_000 + (i % 6) * 2_000;
        let rtt_us = 30_000 + (i % 10) * 5_000;
        let mut op_evs = op_events(i, i, i * 1_000_000, queue_us, rtt_us, ok);
        let pos = [i as f64 * 0.5, 64.0, 0.0];
        op_evs[0].own = Some(pos);
        events.extend(op_evs);
        server.push(ServerOp {
            op: i,
            outcome: if ok {
                Outcome::Applied
            } else {
                Outcome::NotExecuted
            },
            own: Some([pos[0] + 0.25, 64.0, 0.0]),
            ..ServerOp::default()
        });
    }
    // 间隔 5 分钟的 2 次偶发拉回，不应触发。
    for (idx, t_s) in [120u64, 420].into_iter().enumerate() {
        let mut rb = Event::new(Kind::Rollback, 1000 + idx as u64, Action::Move);
        rb.t_us = t_s * 1_000_000;
        events.push(rb);
    }
    let chunks = ChunkCapture {
        chunks: (0..25i64)
            .map(|x| {
                let mut r = ChunkRecord::new([x, 0, 0], ChunkStage::Generating);
                r.stuck_us = 350_000;
                r
            })
            .collect(),
        ..Default::default()
    };
    let input = AlertInput::default()
        .with_op_capture(&OpCapture {
            start_unix_ms: 0,
            events,
            server,
        })
        .with_chunks(chunks)
        .with_frames(frames);
    let alerts = evaluate(&input, &th);
    assert!(alerts.is_empty(), "unexpected false positives: {alerts:?}");
}

#[test]
fn render_report_outputs_mw_diag_summary_and_alerts_section() {
    let mut stalled = ChunkRecord::new([1, 0, 2], ChunkStage::Requested);
    stalled.stuck_us = 2_800_000;
    let input = AlertInput::default().with_chunks(ChunkCapture {
        chunks: vec![stalled],
        ..Default::default()
    });
    let alerts = evaluate(&input, &Thresholds::default());
    let text = render_report(&alerts, Header::default());
    assert!(text.starts_with("mw-diag/1 "), "{text}");
    assert!(text.contains("code=chunk_timeout"), "{text}");
    assert!(text.contains("== alerts =="), "{text}");
    assert!(text.contains("see=chunk:(1,0,2)"), "{text}");
    assert!(text.contains("basis=measured"), "{text}");
    assert!(format_one_line(&alerts).is_some_and(|s| s.contains("区块超时不出")));
    assert!(format_one_line(&[]).is_none());
}

#[test]
fn state_mismatch_triggers_on_report_and_op_drift() {
    use crate::states::{First, Mark, Part, Report as StateReport, Row as StateRow};
    let th = Thresholds::default();
    let report = StateReport {
        world: "test".into(),
        runs: ["a".into(), "b".into()],
        parts: vec![Part {
            times: vec![100, 200],
            rows: vec![StateRow {
                name: "inventory".into(),
                marks: vec![Mark::Still, Mark::Differs],
                first: Some(First {
                    at: 1,
                    sizes: [Some(10), Some(12)],
                    offset: 4,
                }),
            }],
        }],
    };
    let alerts = evaluate(&AlertInput::default().with_states(report), &th);
    let a = alerts
        .iter()
        .find(|a| a.code == AlertCode::StateMismatch)
        .expect("should trigger state_mismatch");
    assert_eq!(
        a.target,
        AlertTarget::State {
            at_ms: 200,
            system: "inventory".into()
        }
    );
    let mut q = Event::new(Kind::Queued, 1, Action::Attack);
    (q.ev, q.op, q.target) = (77, 5, Some([0.0, 64.0, 0.0]));
    let mut r = Event::new(Kind::Reply, 1, Action::Attack);
    (r.op, r.outcome) = (5, Outcome::Applied);
    let s = ServerOp {
        op: 5,
        outcome: Outcome::Applied,
        target: Some([2.5, 64.0, 0.0]),
        ..ServerOp::default()
    };
    // 飞行时自身位置隔着一次上报，差 2.5 格也不算不一致。
    let mut flying = q;
    (flying.own, flying.target) = (flying.target, None);
    let lagging = OpCapture {
        start_unix_ms: 0,
        events: vec![flying, r],
        server: vec![ServerOp {
            own: s.target,
            target: None,
            ..s
        }],
    };
    assert!(evaluate(&AlertInput::default().with_op_capture(&lagging), &th).is_empty());
    let cap = OpCapture {
        start_unix_ms: 0,
        events: vec![q, r],
        server: vec![s],
    };
    assert!(evaluate(&AlertInput::default().with_op_capture(&cap), &th)
        .iter()
        .any(|a| a.code == AlertCode::StateMismatch));
    let ok_s = ServerOp {
        target: Some([0.2, 64.0, 0.1]),
        ..s
    };
    let ok_cap = OpCapture {
        server: vec![ok_s],
        ..cap
    };
    assert!(
        !evaluate(&AlertInput::default().with_op_capture(&ok_cap), &th)
            .iter()
            .any(|a| a.code == AlertCode::StateMismatch)
    );
}

#[test]
fn chunk_timeout_distinguishes_rejected_busy_and_unreadable_causes() {
    let th = Thresholds::default();
    let eval = |reason: &str| {
        let mut rec = ChunkRecord::new([1, 2, 3], ChunkStage::Failed);
        rec.reason = reason.to_owned();
        let cap = ChunkCapture {
            chunks: vec![rec],
            ..Default::default()
        };
        let alerts = evaluate(&AlertInput::default().with_chunks(cap), &th);
        alerts
            .into_iter()
            .find(|a| a.code == AlertCode::ChunkTimeout)
            .expect("should trigger chunk_timeout")
            .cause
    };

    let rejected = eval("request rejected");
    assert!(
        rejected.contains("服务端拒绝了该区块请求") && rejected.contains("request rejected"),
        "{rejected}"
    );
    assert!(!rejected.contains("区域文件"), "{rejected}");

    let busy = eval("server busy");
    assert!(
        busy.contains("服务端加载队列繁忙或等待超时") && busy.contains("server busy"),
        "{busy}"
    );
    assert!(!busy.contains("区域文件"), "{busy}");

    let corrupt = eval("terrain_unreadable: region 0.0.0 corrupt");
    assert!(
        corrupt.contains("区块读取或解码失败，请核对失败原因与区域文件"),
        "{corrupt}"
    );

    let empty = eval("");
    assert_eq!(empty, "区块读取或解码失败，请核对失败原因与区域文件");
}
