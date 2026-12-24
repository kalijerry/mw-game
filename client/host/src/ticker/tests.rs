//! `ticker` 的测试。

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn set_paused_waits_for_in_flight_tick_and_resumes_cleanly() {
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
            {
                let _guard = TickGuard(&worker_shared);
                worker_started.fetch_add(1, Ordering::SeqCst);
                if first {
                    first = false;
                    entered_tx.send(()).unwrap();
                    release_rx.recv().unwrap();
                }
                worker_finished.fetch_add(1, Ordering::SeqCst);
            }
        }
    });

    entered_rx.recv().unwrap();
    let pauser_shared = Arc::clone(&shared);
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let pauser = std::thread::spawn(move || {
        pauser_shared.set_paused(true);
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

    shared.set_paused(false);
    let deadline = Instant::now() + Duration::from_secs(2);
    while finished.load(Ordering::SeqCst) < 2 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(finished.load(Ordering::SeqCst) >= 2);
    shared.tell(|w| w.stop = true);
    handle.join().unwrap();
}
