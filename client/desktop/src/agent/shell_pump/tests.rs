//! `shell_pump` 模块单元测试：加载页只读进度、快照、超时、取消与延迟命令分发。

use super::*;
use crate::agent::DeferredReq;
use std::path::PathBuf;
use std::sync::mpsc;

#[test]
fn loading_state_reports_progress_timeout_and_escape_cancel() {
    let t0 = Instant::now();
    let mut st = LoadingAgentState::with_timeout(Duration::from_millis(200));
    st.observe(t0, 7);
    let (resp, act) = handle_loading_cmd(
        &mut st,
        &json!({"cmd": "agent.state"}),
        t0 + Duration::from_millis(50),
    );
    assert_eq!(act, LoadingPumpExit::Stay);
    assert_eq!(resp["screen"], "loading");
    assert_eq!(resp["loading"]["job_id"], 7);
    assert_eq!(resp["loading"]["active"], true);
    assert_eq!(resp["loading"]["phase"], "initializing");
    assert_eq!(resp["loading"]["indeterminate"], true);
    assert!(resp["loading"]["progress_percent"].is_null());
    assert!(!resp["loading"]["phase_label"].as_str().unwrap().is_empty());
    let (_, act) = handle_loading_cmd(&mut st, &json!({"cmd": "agent.key", "key": "Escape"}), t0);
    assert_eq!(act, LoadingPumpExit::Cancel);
    assert!(st.check_timeout(t0 + Duration::from_millis(250)));
    assert_eq!(
        st.progress_json(t0 + Duration::from_millis(250))["loading"]["timed_out"],
        true
    );
}

#[test]
fn loading_state_reports_indeterminate_and_determinate_snapshots_and_resets_on_new_job() {
    let t0 = Instant::now();
    let mut st = LoadingAgentState::default();
    st.observe(t0, 1);
    st.set_snapshot(LoadingSnapshot {
        kind: "create",
        step: "background_work",
        phase: "load_world",
        phase_label: "载入世界与维度…".into(),
        phase_step: 3,
        phase_steps: 5,
        progress_percent: None,
        done: None,
        total: None,
        detail: None,
    });
    let indeterminate = st.progress_json(t0 + Duration::from_millis(120));
    assert_eq!(indeterminate["loading"]["kind"], "create");
    assert_eq!(indeterminate["loading"]["step"], "background_work");
    assert_eq!(indeterminate["loading"]["phase"], "load_world");
    assert_eq!(indeterminate["loading"]["phase_label"], "载入世界与维度…");
    assert_eq!(indeterminate["loading"]["phase_step"], 3);
    assert_eq!(indeterminate["loading"]["phase_steps"], 5);
    assert_eq!(indeterminate["loading"]["indeterminate"], true);
    assert!(indeterminate["loading"]["progress_percent"].is_null());
    assert!(indeterminate["loading"]["done"].is_null());
    assert!(indeterminate["loading"]["total"].is_null());

    st.set_snapshot(LoadingSnapshot {
        kind: "create",
        step: "prepare_chunks",
        phase: "prepare_chunks",
        phase_label: "准备附近区块 12/25".into(),
        phase_step: 4,
        phase_steps: 5,
        progress_percent: Some(48),
        done: Some(12),
        total: Some(25),
        detail: Some("正在预热".into()),
    });
    let det = st.progress_json(t0 + Duration::from_millis(240));
    assert_eq!(det["loading"]["indeterminate"], false);
    assert_eq!(det["loading"]["progress_percent"], 48);
    assert_eq!(det["loading"]["done"], 12);
    assert_eq!(det["loading"]["total"], 25);
    assert_eq!(det["loading"]["detail"], "正在预热");

    // 切换任务号时不得残留上一任务的快照。
    st.observe(t0 + Duration::from_millis(300), 2);
    let next = st.progress_json(t0 + Duration::from_millis(310));
    assert_eq!(next["loading"]["job_id"], 2);
    assert_eq!(next["loading"]["phase"], "initializing");
    assert!(next["loading"]["progress_percent"].is_null());

    st.reset();
    assert!(st.snapshot().is_none());
}

#[test]
fn loading_deferred_accepts_screenshot_and_wait_and_rejects_other_commands() {
    let t0 = Instant::now();
    let mut runner = TaskRunner::default();

    let (tx, _rx) = mpsc::channel();
    let mut captured: Option<PathBuf> = None;
    let mut redrawn = false;
    loading_info::dispatch_deferred_with(
        DeferredReq {
            req: json!({"cmd": "agent.screenshot", "path": "/tmp/mw-loading-test.png"}),
            reply: tx,
        },
        &mut runner,
        t0,
        |path, _reply| captured = Some(path),
        || redrawn = true,
    );
    assert_eq!(captured, Some(PathBuf::from("/tmp/mw-loading-test.png")));
    assert!(redrawn);

    let (tx_wait, _rx_wait) = mpsc::channel();
    loading_info::dispatch_deferred_with(
        DeferredReq {
            req: json!({"cmd": "agent.wait", "seconds": 0.25}),
            reply: tx_wait,
        },
        &mut runner,
        t0,
        |_, _| panic!("unexpected screenshot"),
        || panic!("unexpected redraw"),
    );
    assert!(runner.busy());

    let (tx_bad, rx_bad) = mpsc::channel();
    loading_info::dispatch_deferred_with(
        DeferredReq {
            req: json!({"cmd": "agent.act", "forward": true}),
            reply: tx_bad,
        },
        &mut runner,
        t0,
        |_, _| panic!("unexpected screenshot"),
        || panic!("unexpected redraw"),
    );
    let err = rx_bad.try_recv().unwrap();
    assert_eq!(err["ok"], false);
    assert!(err["error"].as_str().unwrap().contains("loading"));
}
