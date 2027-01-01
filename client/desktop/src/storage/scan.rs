//! 大存档的只读批次由桌面宿主调度，当前读档线程也参与校验。

use std::thread;

pub(crate) fn schedule_save_checks(count: usize, check: &(dyn Fn(usize) + Sync)) {
    if count == 0 {
        return;
    }
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(count);
    thread::scope(|scope| {
        for i in 1..workers {
            // 线程创建失败时该批次留给存档层补齐，仍会检查每个文件。
            let _ = thread::Builder::new()
                .name("save-check".into())
                .spawn_scoped(scope, move || {
                    for batch in (i..count).step_by(workers) {
                        check(batch);
                    }
                });
        }
        for batch in (0..count).step_by(workers) {
            check(batch);
        }
    });
}
