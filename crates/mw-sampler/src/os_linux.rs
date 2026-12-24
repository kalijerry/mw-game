//! Linux：对正在运行的线程发信号，在信号处理函数里用 `backtrace` 抓栈。
#![allow(unsafe_code)]

use crate::MAX_FRAMES;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Once;
use std::time::{Duration, Instant};

/// 处理函数和信号返回桩占掉的帧数。
const SKIP: usize = 2;
/// 等一个线程应答的上限。
const WAIT: Duration = Duration::from_millis(2);

static FRAMES: [AtomicUsize; MAX_FRAMES + SKIP] =
    [const { AtomicUsize::new(0) }; MAX_FRAMES + SKIP];
/// 等待应答的线程号；0 表示没有。处理函数认领后清零。
static WANTED: AtomicUsize = AtomicUsize::new(0);
static COUNT: AtomicUsize = AtomicUsize::new(0);
static DONE: AtomicBool = AtomicBool::new(false);
/// 同一时间只能有一个采样器用这组全局缓冲。
static BUSY: AtomicBool = AtomicBool::new(false);
static INSTALL: Once = Once::new();

extern "C" fn on_signal(_signal: libc::c_int) {
    // SAFETY: gettid 可在信号处理函数里调用。
    let tid = unsafe { libc::gettid() } as usize;
    if WANTED
        .compare_exchange(tid, 0, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let mut buffer = [std::ptr::null_mut::<libc::c_void>(); MAX_FRAMES + SKIP];
    // SAFETY: 缓冲大小与传入的上限一致；首次调用的加载动作在安装处理函数前已做过。
    let count = unsafe { libc::backtrace(buffer.as_mut_ptr(), buffer.len() as libc::c_int) };
    let count = usize::try_from(count).unwrap_or(0).min(buffer.len());
    for (slot, frame) in FRAMES.iter().zip(&buffer[..count]) {
        slot.store(*frame as usize, Ordering::Relaxed);
    }
    COUNT.store(count, Ordering::Relaxed);
    DONE.store(true, Ordering::Release);
}

fn install() {
    INSTALL.call_once(|| {
        let mut warm = [std::ptr::null_mut::<libc::c_void>(); 4];
        // SAFETY: 预热，让 backtrace 在信号处理函数之外完成首次加载。
        unsafe { libc::backtrace(warm.as_mut_ptr(), 4) };
        // SAFETY: 全零的 sigaction 合法；处理函数只做可重入的操作。
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = on_signal as *const () as usize;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            libc::sigaction(libc::SIGPROF, &action, std::ptr::null_mut());
        }
    });
}

/// 只采状态为运行中的线程，睡眠和等待的不打扰。
fn running(tid: usize) -> bool {
    std::fs::read_to_string(format!("/proc/self/task/{tid}/stat"))
        .is_ok_and(|s| s.rsplit_once(") ").is_some_and(|(_, r)| r.starts_with('R')))
}

pub(crate) struct Source;

impl Source {
    pub(crate) fn new() -> Result<Self, String> {
        if BUSY.swap(true, Ordering::AcqRel) {
            return Err("已经有一个采样在进行".into());
        }
        install();
        Ok(Source)
    }

    pub(crate) fn sample(&mut self, mut record: impl FnMut(u64, &dyn Fn() -> String, &[usize])) {
        let Ok(tasks) = std::fs::read_dir("/proc/self/task") else {
            return;
        };
        // SAFETY: gettid、getpid 没有参数和副作用。
        let (own, pid) = unsafe { (libc::gettid() as usize, libc::getpid()) };
        for task in tasks.flatten() {
            let Some(tid) = task.file_name().to_str().and_then(|n| n.parse().ok()) else {
                continue;
            };
            if tid == own || !running(tid) {
                continue;
            }
            DONE.store(false, Ordering::Release);
            WANTED.store(tid, Ordering::Release);
            // SAFETY: 只向本进程的线程发已装好处理函数的信号；线程已退出时返回错误。
            if unsafe { libc::syscall(libc::SYS_tgkill, pid, tid, libc::SIGPROF) } != 0 {
                continue;
            }
            let started = Instant::now();
            while !DONE.load(Ordering::Acquire) && started.elapsed() < WAIT {
                std::hint::spin_loop();
            }
            // 超时就撤回请求；撤不回说明处理函数正在写，等它写完丢掉。
            if !DONE.load(Ordering::Acquire) {
                if WANTED.swap(0, Ordering::AcqRel) == 0 {
                    while !DONE.load(Ordering::Acquire) {
                        std::thread::yield_now();
                    }
                }
                continue;
            }
            let count = COUNT.load(Ordering::Relaxed);
            let mut frames = [0usize; MAX_FRAMES];
            let used = count.saturating_sub(SKIP);
            for (out, slot) in frames.iter_mut().zip(&FRAMES[SKIP.min(count)..]).take(used) {
                *out = slot.load(Ordering::Relaxed);
            }
            let name = || {
                std::fs::read_to_string(format!("/proc/self/task/{tid}/comm"))
                    .map_or_else(|_| tid.to_string(), |n| n.trim().to_owned())
            };
            record(tid as u64, &name, &frames[..used.min(MAX_FRAMES)]);
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}
