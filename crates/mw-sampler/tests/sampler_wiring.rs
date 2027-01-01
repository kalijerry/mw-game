//! `mw-sampler` 跨模块接线集成测试：覆盖采样参数钳位、单实例互斥、
//! 到期自动停止、丢弃释放、样本排序与帧数上限、以及与 `mw-stack` 的编码回环。

#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_env = "gnu")
))]
mod supported {
    use mw_sampler::{Profile, Sampler};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// 进程内同时只允许一个采样器，串行执行测试以免相互抢占。
    static SERIAL: Mutex<()> = Mutex::new(());

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn spawn_busy(name: &str) -> (Arc<AtomicBool>, std::thread::JoinHandle<u64>) {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let mut acc = 0u64;
                while !flag.load(Ordering::Relaxed) {
                    acc = std::hint::black_box(acc.wrapping_mul(31).wrapping_add(1));
                }
                acc
            })
            .expect("busy worker thread should spawn");
        (stop, handle)
    }

    #[test]
    fn hz_clamped_and_zero_limit_finishes_empty() {
        let _guard = lock();

        let low = Sampler::start(0, Duration::ZERO, "wiring-low").expect("start low hz");
        let low_profile = low.stop().expect("stop low hz");
        assert_eq!(low_profile.hz, 1);
        assert_eq!(low_profile.build, "wiring-low");
        assert_eq!(low_profile.os, std::env::consts::OS);
        assert_eq!(low_profile.total(), 0);
        assert!(low_profile.samples.is_empty());
        assert!(low_profile.threads.is_empty());
        assert!(low_profile.modules.is_empty());
        assert_eq!(Profile::parse(&low_profile.encode()), Some(low_profile));

        let high = Sampler::start(50_000, Duration::ZERO, "wiring-high").expect("start high hz");
        let high_profile = high.stop().expect("stop high hz");
        assert_eq!(high_profile.hz, 1000);
        assert_eq!(high_profile.build, "wiring-high");
        assert_eq!(high_profile.os, std::env::consts::OS);
        assert_eq!(high_profile.total(), 0);
        assert_eq!(Profile::parse(&high_profile.encode()), Some(high_profile));
    }

    #[test]
    fn rejects_second_concurrent_sampler_until_stopped() {
        let _guard = lock();

        let first = Sampler::start(50, Duration::from_secs(5), "first").expect("start first");
        let second = Sampler::start(50, Duration::from_secs(5), "second");
        assert!(
            second.is_err(),
            "second concurrent sampler must be rejected"
        );

        let profile = first.stop().expect("stop first");
        assert_eq!(profile.build, "first");

        let third = Sampler::start(50, Duration::ZERO, "third").expect("start after stop");
        let third_profile = third.stop().expect("stop third");
        assert_eq!(third_profile.build, "third");
    }

    #[test]
    fn auto_stops_when_limit_expires() {
        let _guard = lock();

        let sampler =
            Sampler::start(100, Duration::from_millis(80), "auto-stop").expect("start auto-stop");
        let mut stopped = false;
        for _ in 0..100 {
            if !sampler.running() {
                stopped = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(stopped, "sampler should stop after limit expires");

        let profile = sampler.stop().expect("stop expired sampler");
        assert_eq!(profile.build, "auto-stop");
        assert_eq!(profile.hz, 100);
        assert_eq!(Profile::parse(&profile.encode()), Some(profile));
    }

    #[test]
    fn drop_releases_sampler_slot_for_reuse() {
        let _guard = lock();

        let sampler = Sampler::start(100, Duration::from_secs(5), "dropped").expect("start");
        drop(sampler);

        // Drop sets the stop flag; the worker thread releases the slot upon exit.
        let mut next = None;
        for _ in 0..100 {
            if let Ok(s) = Sampler::start(100, Duration::ZERO, "after-drop") {
                next = Some(s);
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let next = next.expect("sampler slot should be released after drop");
        let profile = next.stop().expect("stop after-drop");
        assert_eq!(profile.build, "after-drop");
    }

    #[test]
    fn samples_are_sorted_bounded_and_round_trip_through_mw_stack() {
        let _guard = lock();

        let (stop_a, worker_a) = spawn_busy("wiring-a");
        let (stop_b, worker_b) = spawn_busy("wiring-b");

        let sampler =
            Sampler::start(200, Duration::from_secs(5), "wiring-prof").expect("start sampler");
        std::thread::sleep(Duration::from_millis(400));
        let profile = sampler.stop().expect("stop sampler");

        stop_a.store(true, Ordering::Relaxed);
        stop_b.store(true, Ordering::Relaxed);
        let _ = worker_a.join();
        let _ = worker_b.join();

        assert_eq!(profile.build, "wiring-prof");
        assert_eq!(profile.os, std::env::consts::OS);
        assert_eq!(profile.hz, 200);
        assert!(profile.total() > 0, "expected at least one sample");

        let sum: u64 = profile.samples.iter().map(|s| s.count).sum();
        assert_eq!(sum, profile.total());

        for sample in &profile.samples {
            assert!(sample.count > 0, "sample count must be positive");
            assert!(
                sample.thread < profile.threads.len(),
                "thread index out of bounds"
            );
            assert!(!sample.frames.is_empty(), "empty frame stack stored");
            assert!(
                sample.frames.len() <= 64,
                "frame stack exceeds sampler MAX_FRAMES (64): {}",
                sample.frames.len()
            );
            for frame in &sample.frames {
                if let Some(module_idx) = frame.module {
                    assert!(
                        module_idx < profile.modules.len(),
                        "module index out of bounds"
                    );
                }
            }
        }

        for pair in profile.samples.windows(2) {
            let ordering = pair[1]
                .count
                .cmp(&pair[0].count)
                .then(pair[0].thread.cmp(&pair[1].thread));
            assert!(
                ordering.is_le(),
                "samples not sorted by (count desc, thread asc): {pair:?}"
            );
        }

        let encoded = profile.encode();
        assert!(encoded.starts_with("mwprof/1\n"));
        assert_eq!(Profile::parse(&encoded), Some(profile));
        assert_eq!(Profile::parse(""), None);
        assert_eq!(Profile::parse("invalid/1\n"), None);
    }
}

#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_env = "gnu")
)))]
#[test]
fn unsupported_platform_returns_error() {
    use mw_sampler::Sampler;
    use std::time::Duration;

    assert!(Sampler::start(100, Duration::from_millis(10), "unsupported").is_err());
}
