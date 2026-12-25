//! 进程内采样器：按固定频率记下正在占用处理器的线程的调用栈。只在手动开启时运行。
//!
//! 公开接口：[`Sampler::start`] 开始，[`Sampler::stop`] 结束并取回 [`Profile`]。
//! 没开启时不建线程、不装任何钩子，开销为零。到时长上限自动停止采样，内存有上限。
//! 支持 x86-64 的 Windows 和用 glibc 的 Linux；macOS 和其他平台不支持，[`Sampler::start`] 返回错误。
#![warn(missing_docs)]
#![deny(unsafe_code)]

#[cfg_attr(all(windows, target_arch = "x86_64"), path = "os_windows.rs")]
#[cfg_attr(all(target_os = "linux", target_env = "gnu"), path = "os_linux.rs")]
#[cfg_attr(
    not(any(
        all(windows, target_arch = "x86_64"),
        all(target_os = "linux", target_env = "gnu")
    )),
    path = "os_none.rs"
)]
mod os;
mod store;

pub use mw_stack::Profile;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// 每个样本最多记的帧数。
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_env = "gnu")
))]
pub(crate) const MAX_FRAMES: usize = 64;

/// 正在进行的一次采样。
pub struct Sampler {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Profile>>,
}

impl Sampler {
    /// 以每秒 `hz` 次开始采样，最长 `limit`。
    pub fn start(hz: u32, limit: Duration, build: &str) -> Result<Self, String> {
        let hz = hz.clamp(1, 1000);
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let build = build.to_owned();
        let mut source = os::Source::new()?;
        let thread = std::thread::Builder::new()
            .name("mw-sampler".into())
            .spawn(move || {
                let started = Instant::now();
                let interval = Duration::from_secs(1) / hz;
                let mut store = store::Store::default();
                let mut next = started;
                while !flag.load(Ordering::Relaxed) && started.elapsed() < limit {
                    source.sample(|id, name, frames| store.add(id, name, frames));
                    next += interval;
                    match next.checked_duration_since(Instant::now()) {
                        Some(wait) => std::thread::sleep(wait),
                        // 落后时不追赶，免得连续采样。
                        None => next = Instant::now(),
                    }
                }
                store.finish(build, hz, started.elapsed())
            })
            .map_err(|e| format!("采样线程没能启动：{e}"))?;
        Ok(Sampler {
            stop,
            thread: Some(thread),
        })
    }

    /// 是否还在采（到时长上限后为 `false`）。
    pub fn running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// 停止并取回结果。
    pub fn stop(mut self) -> Result<Profile, String> {
        self.stop.store(true, Ordering::Relaxed);
        let thread = self.thread.take().ok_or("采样已经结束")?;
        thread.join().map_err(|_| "采样线程出错".into())
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
