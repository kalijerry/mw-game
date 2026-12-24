//! 调试器状态检查与改动来源记录的单元测试：容量上限、授权策略与多来源查询。

use super::*;
use mw_optrace::history::ChangeCause;

#[test]
fn history_log_respects_enabled_and_fixed_capacity() {
    let log = HistoryLog::new(3);
    let p1 = HistoryTarget::Block([1, 64, 1]);
    let p2 = HistoryTarget::Block([2, 64, 2]);
    let mob = HistoryTarget::Entity(7);

    log.set_enabled(false);
    log.record(10, p1, ChangeCause::Fluid, "ignored");
    assert_eq!(log.len(), 0);

    log.set_enabled(true);
    log.record(
        100,
        p1,
        ChangeCause::Player { player: 1, op: 5 },
        "set stone",
    );
    log.record(
        200,
        p1,
        ChangeCause::Machine {
            pos: [0, 64, 1],
            kind: "output".into(),
        },
        "gear x1",
    );
    log.record(300, p2, ChangeCause::Blast { owner: 1 }, "blast -> air");
    log.record(400, mob, ChangeCause::Blast { owner: 0 }, "blast hurt");

    assert_eq!(log.len(), 3, "容量为 3 时最旧记录应被淘汰");
    let p1_hist = log.for_target(p1, 10);
    assert_eq!(p1_hist.len(), 1);
    assert!(matches!(p1_hist[0].cause, ChangeCause::Machine { .. }));
    let p2_hist = log.for_target(p2, 10);
    assert_eq!(p2_hist.len(), 1);
    assert!(matches!(p2_hist[0].cause, ChangeCause::Blast { owner: 1 }));
    let mob_hist = log.for_target(mob, 10);
    assert_eq!(mob_hist.len(), 1);
    assert!(matches!(mob_hist[0].cause, ChangeCause::Blast { owner: 0 }));
}

#[test]
fn history_authorization_allows_host_and_gates_others() {
    let log = HistoryLog::default();
    assert!(log.allows(true, false), "房主默认可查（含 solo_server）");
    assert!(!log.allows(false, false), "未共享时其他玩家被拒");
    assert!(log.allows(false, true), "共享 optrace 时同步放行");
    log.shared.store(true, Ordering::Relaxed);
    assert!(log.allows(false, false), "单独共享 inspect 时放行");
}

#[test]
fn inspect_snapshot_reports_block_and_history_for_all_three_causes() {
    let log = HistoryLog::default();
    let pos = [12, 64, -8];
    let target = HistoryTarget::Block(pos);
    log.record(
        100,
        target,
        ChangeCause::Player { player: 1, op: 3 },
        "set base:stone",
    );
    log.record(
        250,
        target,
        ChangeCause::Machine {
            pos: [11, 64, -8],
            kind: "output".into(),
        },
        "base:gear x1",
    );
    log.record(400, target, ChangeCause::Blast { owner: 1 }, "blast -> air");

    let mut snap = InspectSnapshot::new(target, 450);
    snap.state_lines.push(("id".into(), "base:air".into()));
    snap.history = log.for_target(target, MAX_INSPECT_HISTORY);

    let rep = mw_optrace::history::report(&snap, mw_optrace::text::Header::default(), &[]);
    let text = rep.render(
        &mw_optrace::text::Limits::default(),
        &mw_optrace::text::Redactor::default(),
    );
    assert!(text.contains("cause=blast"), "{text}");
    assert!(text.contains("cause=machine"), "{text}");
    assert!(text.contains("cause=player"), "{text}");
    assert!(text.contains("t=400ms"), "{text}");
    assert!(text.contains("t=250ms"), "{text}");
    assert!(text.contains("t=100ms"), "{text}");
}
