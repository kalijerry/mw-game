//! 抓取当前线程的调用栈地址，写成与机器无关的“模块＋偏移”。
//!
//! 玩家手里的程序不带行号信息（Windows 上连函数名都不在程序里），所以现场只记地址，
//! 事后由 `mw-symbols` 按构建编号对上符号文件再还原。模块只记文件名，不记路径。
//!
//! 公开接口：[`capture`] 抓栈，[`Capture`] 与报告文本互转，[`build_id`] 读程序或符号文件的构建编号。
//! 本包不依赖任何项目模块。支持 Windows、macOS 和用 glibc 的 Linux，其他平台抓到空栈。
#![warn(missing_docs)]
#![deny(unsafe_code)]

mod id;
mod report;

#[cfg_attr(windows, path = "os_windows.rs")]
#[cfg_attr(
    any(all(target_os = "linux", target_env = "gnu"), target_os = "macos"),
    path = "os_unix.rs"
)]
#[cfg_attr(
    not(any(
        windows,
        all(target_os = "linux", target_env = "gnu"),
        target_os = "macos"
    )),
    path = "os_none.rs"
)]
mod os;

pub use id::build_id;
pub use report::{Capture, Frame, Module, SECTION};

/// 最多抓取的帧数。
pub const MAX_FRAMES: usize = 96;

/// 抓取当前线程的调用栈，最内层在前。会分配内存并读程序文件，只用于崩溃等低频场合。
pub fn capture() -> Capture {
    let mut out = Capture::default();
    let mut bases: Vec<usize> = Vec::new();
    for address in os::frames(MAX_FRAMES) {
        let Some((base, path)) = os::module_of(address) else {
            out.frames.push(Frame {
                module: None,
                offset: address as u64,
            });
            continue;
        };
        let index = bases.iter().position(|b| *b == base).unwrap_or_else(|| {
            bases.push(base);
            out.modules.push(Module {
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                id: build_id(&path),
            });
            bases.len() - 1
        });
        out.frames.push(Frame {
            module: Some(index),
            offset: address.saturating_sub(base) as u64,
        });
    }
    out
}
