//! Linux（glibc）与 macOS：`backtrace` 抓栈，`dladdr` 查地址所属模块。
#![allow(unsafe_code)]

use std::ffi::{c_void, CStr, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

pub(crate) fn frames(max: usize) -> Vec<usize> {
    let mut buffer = vec![std::ptr::null_mut::<c_void>(); max];
    // SAFETY: buffer 有 max 个可写元素，backtrace 最多写这么多。
    let count = unsafe { libc::backtrace(buffer.as_mut_ptr(), max as libc::c_int) };
    buffer[..usize::try_from(count).unwrap_or(0).min(max)]
        .iter()
        .map(|p| *p as usize)
        .collect()
}

fn lookup(address: usize) -> Option<(usize, PathBuf)> {
    let mut info = std::mem::MaybeUninit::<libc::Dl_info>::zeroed();
    // SAFETY: dladdr 只把地址当数值查表，结果写进 info。
    let found = unsafe { libc::dladdr(address as *const c_void, info.as_mut_ptr()) };
    if found == 0 {
        return None;
    }
    // SAFETY: 调用成功后 info 已填好；全零也是合法的初值。
    let info = unsafe { info.assume_init() };
    if info.dli_fname.is_null() {
        return None;
    }
    // SAFETY: dli_fname 指向装载器持有的以零结尾的字符串。
    let name = unsafe { CStr::from_ptr(info.dli_fname) };
    let path = PathBuf::from(OsStr::from_bytes(name.to_bytes()));
    Some((info.dli_fbase as usize, path))
}

pub(crate) fn module_of(address: usize) -> Option<(usize, PathBuf)> {
    let (base, path) = lookup(address)?;
    // 主程序的名字可能只是启动命令里写的那一段，打不开文件，换成实际路径。
    let own = lookup(module_of as *const () as usize).map(|(own, _)| own);
    if own == Some(base) {
        if let Ok(exe) = std::env::current_exe() {
            return Some((base, exe));
        }
    }
    Some((base, path))
}
