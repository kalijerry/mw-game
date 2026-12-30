//! 截止时刻、失焦与等待计量的回归用例。

use super::*;

#[test]
fn focus_loss_caps_at_thirty_and_keeps_lower_user_caps() {
    assert_eq!(effective_cap(0, true), 0);
    assert_eq!(effective_cap(240, true), 240);
    assert_eq!(effective_cap(0, false), 30);
    assert_eq!(effective_cap(240, false), 30);
    assert_eq!(effective_cap(15, false), 15);
}

#[test]
fn a_new_pacer_is_foreground_until_told_otherwise() {
    let mut p = Pacer::new();
    assert!(!p.background());
    p.on_event(&WindowEvent::Focused(false));
    assert!(p.background() && !p.hidden());
    p.on_event(&WindowEvent::Focused(true));
    assert!(!p.background());
}

#[test]
fn an_open_debugger_keeps_the_game_at_full_rate() {
    let mut p = Pacer::new();
    p.on_event(&WindowEvent::Focused(false));
    p.stay_awake(true);
    assert!(!p.background());
    p.stay_awake(false);
    assert!(p.background());
}

#[test]
fn early_redraw_keeps_the_deadline_and_small_lateness_does_not_drift() {
    let mut pacer = Pacer::new();
    let start = Instant::now();
    let step = Duration::from_millis(10);
    pacer.finish_frame(start, start + step / 2, 100);

    assert!(!pacer.begin_frame(start + step / 2));
    assert_eq!(pacer.frame_wait(start + step / 2), Some(start + step));
    let late = start + step + Duration::from_millis(1);
    assert!(pacer.begin_frame(late));
    pacer.finish_frame(late, late + step / 2, 100);
    assert_eq!(pacer.frame_wait(late), Some(start + 2 * step));
}

#[test]
fn after_missing_a_full_interval_the_pacer_restarts_from_the_current_frame() {
    let mut pacer = Pacer::new();
    let start = Instant::now();
    let step = Duration::from_millis(10);
    pacer.finish_frame(start, start + step / 2, 100);
    let late = start + 5 * step;
    assert!(pacer.begin_frame(late));
    pacer.finish_frame(late, late + step / 2, 100);
    assert_eq!(pacer.frame_wait(late), Some(late + step));
}

#[test]
fn focus_changes_adjust_a_pending_frame_and_restore_the_user_cap() {
    let mut pacer = Pacer::new();
    let start = Instant::now();
    pacer.finish_frame(start, start, 0);
    assert_eq!(pacer.frame_wait(start), None);
    pacer.on_event(&WindowEvent::Focused(false));
    assert_eq!(
        pacer.frame_wait(start),
        Some(start + interval(BACKGROUND_FPS))
    );
    pacer.on_event(&WindowEvent::Focused(true));
    assert_eq!(pacer.frame_wait(start), None);

    pacer.finish_frame(start, start, 15);
    pacer.on_event(&WindowEvent::Focused(false));
    assert_eq!(pacer.frame_wait(start), Some(start + interval(15)));
}

#[test]
fn only_event_loop_wait_before_the_deadline_counts_towards_pacing() {
    let mut pacer = Pacer::new();
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    pacer.finish_frame(start, at(1), 100);

    pacer.start_wait(at(1));
    assert_eq!(pacer.finish_wait(Some(at(2)), at(3)), Some((at(2), at(3))));
    pacer.start_wait(at(5));
    assert_eq!(
        pacer.finish_wait(Some(at(5)), at(15)),
        Some((at(5), at(10)))
    );
    assert_eq!(pacer.take_waited(), Duration::from_millis(6));
    assert_eq!(pacer.frame_wait(at(15)), None);
}

#[test]
fn an_incomplete_frame_delays_only_automatic_redraws() {
    let mut pacer = Pacer::new();
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    pacer.finish_frame(start, start, 50);
    assert!(pacer.begin_frame(at(20)));

    let retry = at(21) + RETRY;
    assert_eq!(pacer.redraw_wait(at(21)), Some(retry));
    assert_eq!(pacer.redraw_wait(at(22)), Some(retry));
    assert_eq!(pacer.frame_wait(at(22)), None);
    assert!(pacer.begin_frame(at(23)));
    assert_eq!(pacer.redraw_wait(at(24)), Some(retry));

    pacer.finish_frame(at(23), at(25), 50);
    assert_eq!(pacer.redraw_wait(at(25)), Some(at(40)));
}

#[test]
fn resetting_the_pacer_clears_the_automatic_retry() {
    let mut pacer = Pacer::new();
    let start = Instant::now();
    assert!(pacer.begin_frame(start));
    assert_eq!(pacer.redraw_wait(start), Some(start + RETRY));
    assert_eq!(pacer.redraw_wait(start + RETRY), None);
    assert!(pacer.begin_frame(start + RETRY));
    assert_eq!(pacer.redraw_wait(start + RETRY), Some(start + 2 * RETRY));
    pacer.reset_frame();
    assert_eq!(pacer.redraw_wait(start + RETRY), None);
}

#[test]
fn a_window_that_becomes_visible_can_draw_immediately() {
    let mut pacer = Pacer::new();
    let start = Instant::now();
    pacer.finish_frame(start, start, 4);
    assert!(!pacer.set_hidden(true, start));
    assert!(!pacer.begin_frame(start + Duration::from_millis(1)));
    assert!(pacer.set_hidden(false, start + Duration::from_millis(2)));
    assert!(pacer.begin_frame(start + Duration::from_millis(2)));
}

#[test]
fn hidden_ticks_run_at_the_background_rate() {
    let mut p = Pacer::new();
    let t = p.next_tick();
    let step = interval(BACKGROUND_FPS);
    assert!(p.tick_due(t));
    assert!(!p.tick_due(t + step / 2));
    assert!(p.tick_due(t + step));
    // 停了很久之后只补一拍，之后照常。
    let late = t + step * 100;
    assert!(p.tick_due(late));
    assert_eq!(p.next_tick(), late + BREATHER);
}
