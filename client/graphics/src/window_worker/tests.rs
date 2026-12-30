//! 无需图形设备，核对窗口线程收取提交结果的状态。

use super::*;

fn pending_worker() -> (Worker, SyncSender<Result<Completed, String>>) {
    let (outgoing, finished) = mpsc::sync_channel(1);
    let worker = Worker {
        jobs: None,
        finished,
        thread: None,
        wake: None,
        pending: true,
        error: None,
    };
    (worker, outgoing)
}

#[test]
fn busy_poll_preserves_pending_and_reports_the_failure() {
    let (mut worker, outgoing) = pending_worker();
    assert!(matches!(worker.receive(false), Ok(None)));
    assert!(worker.pending);

    assert!(outgoing.try_send(Err("提交失败".into())).is_ok());
    assert_eq!(worker.receive(false).err().as_deref(), Some("提交失败"));
    assert!(!worker.pending);
    assert_eq!(worker.receive(false).err().as_deref(), Some("提交失败"));
}

#[test]
fn disconnected_worker_is_reported_while_pending() {
    let (mut worker, outgoing) = pending_worker();
    drop(outgoing);

    let error = "渲染线程在交还窗口帧前已退出";
    assert_eq!(worker.receive(false).err().as_deref(), Some(error));
    assert!(!worker.pending);
    assert_eq!(worker.receive(false).err().as_deref(), Some(error));
}
