//! `shell_pump` 模块单元测试：加载页只读进度、超时与 Escape 取消判定。

use super::*;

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
    let (_, act) = handle_loading_cmd(&mut st, &json!({"cmd": "agent.key", "key": "Escape"}), t0);
    assert_eq!(act, LoadingPumpExit::Cancel);
    assert!(st.check_timeout(t0 + Duration::from_millis(250)));
    assert_eq!(
        st.progress_json(t0 + Duration::from_millis(250))["loading"]["timed_out"],
        true
    );
}
