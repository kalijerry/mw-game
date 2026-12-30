//! `ticker` 的测试。

use super::*;
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn synchronous_pause_waits_for_an_existing_request_to_finish() {
    let shared = Arc::<Shared>::default();
    let started = Arc::new(AtomicUsize::new(0));
    let finished = Arc::new(AtomicUsize::new(0));
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();

    let worker_shared = Arc::clone(&shared);
    let worker_started = Arc::clone(&started);
    let worker_finished = Arc::clone(&finished);
    let handle = std::thread::spawn(move || {
        let mut last = Instant::now() - BEAT;
        let mut first = true;
        while let Some(_rested) = worker_shared.wait(last + BEAT) {
            last = Instant::now();
            worker_started.fetch_add(1, Ordering::SeqCst);
            if first {
                first = false;
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
            }
            worker_finished.fetch_add(1, Ordering::SeqCst);
            worker_shared.finish_tick(|| {});
        }
    });

    entered_rx.recv().unwrap();
    shared.change_pause(true, false, |_| {}, |_| unreachable!());
    let pauser_shared = Arc::clone(&shared);
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let pauser = std::thread::spawn(move || {
        pauser_shared.change_pause(true, true, |_| unreachable!(), |_| unreachable!());
        done_tx.send(()).unwrap();
    });

    assert!(done_rx.recv_timeout(Duration::from_millis(40)).is_err());
    assert_eq!(finished.load(Ordering::SeqCst), 0);

    release_tx.send(()).unwrap();
    done_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    pauser.join().unwrap();

    assert_eq!(started.load(Ordering::SeqCst), 1);
    assert_eq!(finished.load(Ordering::SeqCst), 1);
    std::thread::sleep(BEAT * 2);
    assert_eq!(started.load(Ordering::SeqCst), 1);

    shared.change_pause(false, true, |_| {}, |_| {});
    let deadline = Instant::now() + Duration::from_secs(2);
    while finished.load(Ordering::SeqCst) < 2 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(finished.load(Ordering::SeqCst) >= 2);
    shared.tell(|w| w.stop = true);
    handle.join().unwrap();
}

#[test]
fn asynchronous_pause_confirms_after_the_active_tick() {
    let shared = Shared::default();
    let held = Cell::new(false);
    let clock_paused = Cell::new(false);
    assert_eq!(shared.wait(Instant::now()), Some(false));

    shared.change_pause(true, false, |paused| held.set(paused), |_| unreachable!());
    assert!(held.get());
    assert!(!clock_paused.get());
    assert!(shared.lock().paused);

    shared.change_pause(true, false, |_| unreachable!(), |_| unreachable!());
    shared.finish_tick(|| clock_paused.set(true));
    assert!(clock_paused.get());

    shared.change_pause(
        false,
        false,
        |paused| {
            assert!(!clock_paused.get());
            held.set(paused);
        },
        |paused| clock_paused.set(paused),
    );
    assert!(!held.get());
    assert_eq!(shared.wait(Instant::now() + BEAT), Some(true));
}

#[test]
fn resume_cancels_an_unconfirmed_pause() {
    let shared = Shared::default();
    let held = Cell::new(false);
    assert_eq!(shared.wait(Instant::now()), Some(false));

    shared.change_pause(true, false, |paused| held.set(paused), |_| unreachable!());
    shared.change_pause(
        false,
        false,
        |paused| held.set(paused),
        |paused| assert!(!paused),
    );
    assert!(!held.get());

    shared.finish_tick(|| panic!("a cancelled pause must not stop the clock"));
    assert_eq!(shared.wait(Instant::now()), Some(false));
}

#[test]
fn asynchronous_pause_confirms_immediately_between_ticks() {
    let shared = Shared::default();
    let held = Cell::new(false);
    let clock_paused = Cell::new(false);

    shared.change_pause(
        true,
        false,
        |paused| held.set(paused),
        |paused| {
            assert!(held.get());
            clock_paused.set(paused);
        },
    );
    assert!(clock_paused.get());
    assert!(shared.lock().paused);
}
