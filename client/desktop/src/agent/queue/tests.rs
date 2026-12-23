use super::*;

#[test]
fn act_starts_holds_and_releases_after_duration() {
    let mut runner = TaskRunner::default();
    let (tx, _rx) = mpsc::channel();
    let t0 = Instant::now();
    let req = ActReq {
        forward: true,
        back: false,
        left: false,
        right: false,
        jump: false,
        sneak: false,
        sprint: false,
        attack: false,
        use_item: false,
        pick: false,
        slot: None,
        scroll: 0,
        seconds: 0.2,
    };
    runner.start(
        ActiveTask::Act {
            req,
            started: false,
            elapsed: Duration::ZERO,
            target: Duration::from_millis(200),
            events_from: 0,
            reply: tx,
        },
        t0,
    );
    assert!(matches!(runner.tick(t0), TickStep::StartAct));
    assert!(matches!(
        runner.tick(t0 + Duration::from_millis(100)),
        TickStep::Pending
    ));
    assert!(matches!(
        runner.tick(t0 + Duration::from_millis(250)),
        TickStep::FinishAct { .. }
    ));
    assert!(!runner.busy());
}

#[test]
fn frames_countdown_finishes_on_exact_frame() {
    let mut runner = TaskRunner::default();
    let (tx, _rx) = mpsc::channel();
    let t0 = Instant::now();
    runner.start(
        ActiveTask::Frames {
            remaining: 2,
            total: 2,
            reply: tx,
        },
        t0,
    );
    assert!(matches!(runner.tick(t0), TickStep::Pending));
    assert!(matches!(
        runner.tick(t0),
        TickStep::FinishFrames { total: 2, .. }
    ));
    assert!(!runner.busy());
}
