//! 一个忙线程应当被采到，栈落在本测试程序里。
#![cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_env = "gnu")
))]

use mw_sampler::Sampler;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[test]
fn busy_thread_shows_up() {
    static STOP: AtomicBool = AtomicBool::new(false);
    let worker = std::thread::Builder::new()
        .name("busy".into())
        .spawn(|| {
            let mut x = 0u64;
            while !STOP.load(Ordering::Relaxed) {
                x = std::hint::black_box(x.wrapping_mul(31).wrapping_add(1));
            }
            x
        })
        .unwrap();
    let sampler = Sampler::start(200, Duration::from_secs(10), "test").unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let profile = sampler.stop().unwrap();
    STOP.store(true, Ordering::Relaxed);
    worker.join().unwrap();
    let busy = profile.threads.iter().position(|n| n == "busy");
    let busy = busy.unwrap_or_else(|| panic!("没采到忙线程：{:?}", profile.threads));
    let count: u64 = profile
        .samples
        .iter()
        .filter(|s| s.thread == busy)
        .map(|s| s.count)
        .sum();
    assert!(count > 10, "样本太少：{count}");
    assert!(!profile.modules.is_empty());
}
