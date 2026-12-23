//! Windows：系统接口抓栈、查地址所属模块。`unsafe` 仅限这三个系统调用。
#![allow(unsafe_code)]

use std::ffi::{c_void, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

/// 按地址查模块，且不增加模块引用计数。
const FROM_ADDRESS_UNCHANGED: u32 = 0x4 | 0x2;

#[link(name = "kernel32")]
extern "system" {
    fn RtlCaptureStackBackTrace(
        skip: u32,
        count: u32,
        frames: *mut *mut c_void,
        hash: *mut u32,
    ) -> u16;
    fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut usize) -> i32;
    fn GetModuleFileNameW(module: usize, name: *mut u16, size: u32) -> u32;
}

pub(crate) fn frames(max: usize) -> Vec<usize> {
    let mut buffer = vec![std::ptr::null_mut::<c_void>(); max];
    // SAFETY: buffer 有 max 个可写元素，系统最多写这么多；不需要散列值。
    let count = unsafe {
        RtlCaptureStackBackTrace(0, max as u32, buffer.as_mut_ptr(), std::ptr::null_mut())
    };
    buffer[..usize::from(count)]
        .iter()
        .map(|p| *p as usize)
        .collect()
}

pub(crate) fn module_of(address: usize) -> Option<(usize, PathBuf)> {
    let mut module = 0usize;
    // SAFETY: 按地址查询时第二个参数只当数值用，不会被解引用；module 可写。
    let found = unsafe {
        GetModuleHandleExW(
            FROM_ADDRESS_UNCHANGED,
            address as *const c_void,
            &mut module,
        )
    };
    if found == 0 {
        return None;
    }
    let mut name = vec![0u16; 1024];
    // SAFETY: name 有 size 个可写元素。
    let len = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) };
    let path = OsString::from_wide(&name[..(len as usize).min(name.len())]);
    Some((module, PathBuf::from(path)))
}
