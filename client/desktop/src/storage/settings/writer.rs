//! 合并窗口中的设置快照，并让后台写盘与同步读写依次执行。

use super::{save_now, FILE};
use mw_telemetry::Level;
use mw_ui::{i18n::tr_args, Settings};
use std::{
    io::{self, Write},
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

const BATCH_WINDOW: Duration = Duration::from_millis(100);

struct Batch {
    settings: Box<Settings>,
    deadline: Instant,
}

struct Queue {
    pending: Option<Batch>,
    worker: bool,
    foreground: bool,
    waiting: usize,
    notice: Option<String>,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    pending: None,
    worker: false,
    foreground: false,
    waiting: 0,
    notice: None,
});
static CHANGED: Condvar = Condvar::new();

fn queue() -> MutexGuard<'static, Queue> {
    QUEUE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wait(state: MutexGuard<'static, Queue>) -> MutexGuard<'static, Queue> {
    CHANGED.wait(state).unwrap_or_else(PoisonError::into_inner)
}

/// 只提交最新快照，序列化和写盘交给后台。
pub fn enqueue_settings(settings: &Settings) {
    let settings = Box::new(settings.clone());
    let mut state = queue();
    let deadline = state
        .pending
        .as_ref()
        .map_or_else(|| Instant::now() + BATCH_WINDOW, |batch| batch.deadline);
    let replaced = state.pending.replace(Batch { settings, deadline });
    let start = !state.worker;
    state.worker = true;
    drop(state);
    drop(replaced);
    if start {
        if let Err(error) = thread::Builder::new()
            .name("settings-writer".into())
            .spawn(run_worker)
        {
            // 保留待写快照，下次提交可重新启动后台写入，同步读写也可补写。
            report(tr_args(
                "desk.storage.settings_save_failed",
                &[("path", FILE), ("reason", &error.to_string())],
            ));
            finish_worker();
        }
    }
}

fn run_worker() {
    if let Err(panic) = std::panic::catch_unwind(run) {
        let reason = panic
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| panic.downcast_ref::<&str>().copied())
            .unwrap_or(FILE);
        let _ = std::panic::catch_unwind(|| {
            report(tr_args(
                "desk.storage.settings_save_failed",
                &[("path", FILE), ("reason", reason)],
            ));
        });
        finish_worker();
    }
}

fn run() {
    while let Some(batch) = take_batch() {
        write_background(&batch.settings);
    }
}

fn take_batch() -> Option<Batch> {
    let mut state = queue();
    loop {
        let Some(batch) = state.pending.as_ref() else {
            state.worker = false;
            CHANGED.notify_all();
            return None;
        };
        if state.foreground {
            state = wait(state);
            continue;
        }
        let remaining = batch.deadline.saturating_duration_since(Instant::now());
        if state.waiting > 0 || remaining.is_zero() {
            return state.pending.take();
        }
        state = CHANGED
            .wait_timeout(state, remaining)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
    }
}

fn finish_worker() {
    queue().worker = false;
    CHANGED.notify_all();
}

fn write_background(settings: &Settings) {
    if let Some(note) = save_now(settings).unwrap_or_else(Some) {
        report(note);
    }
}

fn report(note: String) {
    crate::diag::log(Level::Warn, "voxel_app", &note);
    let _ = writeln!(io::stderr().lock(), "{note}");
    queue().notice = Some(note);
}

/// 取出最新的一条后台设置保存通知。
pub fn take_settings_notice() -> Option<String> {
    queue().notice.take()
}

/// 跳过合并等待，等后台提交已排队的设置。
pub fn flush_settings() {
    with_settings_io(|| ());
}

struct Foreground;

impl Drop for Foreground {
    fn drop(&mut self) {
        queue().foreground = false;
        CHANGED.notify_all();
    }
}

/// 先排空后台，再独占文件直到同步操作完成。期间仍可排入后续快照。
pub(super) fn with_settings_io<R>(op: impl FnOnce() -> R) -> R {
    let mut state = queue();
    state.waiting += 1;
    CHANGED.notify_all();
    while state.worker || state.foreground {
        state = wait(state);
    }
    state.waiting -= 1;
    state.foreground = true;
    let pending = state.pending.take();
    drop(state);
    let _foreground = Foreground;
    if let Some(batch) = pending {
        write_background(&batch.settings);
    }
    op()
}
