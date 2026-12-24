//! x86-64 Windows：挂起线程、取寄存器、按展开表走栈，再恢复。
//!
//! 线程挂起期间不分配内存、不加本进程的锁：被挂起的线程可能正持有它们。
#![allow(unsafe_code)]

use crate::MAX_FRAMES;
use std::collections::HashMap;
use std::ffi::c_void;

const SNAP_THREAD: u32 = 4;
/// 挂起恢复、读寄存器、查信息。
const ACCESS: u32 = 0x0002 | 0x0008 | 0x0040;
/// `CONTEXT_AMD64 | CONTROL | INTEGER | FLOATING_POINT`。
const CONTEXT_FULL: u32 = 0x0010_000B;
const FLAGS_AT: usize = 0x30;
const RSP_AT: usize = 0x98;
const RIP_AT: usize = 0xF8;
/// 一个采样间隔里用掉的处理器周期少于它，就当线程在等。
const BUSY_CYCLES: u64 = 100_000;

/// `CONTEXT` 结构，只按偏移读写用到的几个寄存器。
#[repr(C, align(16))]
struct Context([u8; 1232]);

impl Context {
    fn get(&self, at: usize) -> u64 {
        let mut b = [0u8; 8];
        b.copy_from_slice(&self.0[at..at + 8]);
        u64::from_le_bytes(b)
    }
    fn set(&mut self, at: usize, value: u64) {
        self.0[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }
}

#[repr(C)]
struct ThreadEntry {
    size: u32,
    usage: u32,
    thread: u32,
    process: u32,
    base_priority: i32,
    delta_priority: i32,
    flags: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> isize;
    fn Thread32First(snapshot: isize, entry: *mut ThreadEntry) -> i32;
    fn Thread32Next(snapshot: isize, entry: *mut ThreadEntry) -> i32;
    fn CloseHandle(handle: isize) -> i32;
    fn OpenThread(access: u32, inherit: i32, thread: u32) -> isize;
    fn SuspendThread(thread: isize) -> u32;
    fn ResumeThread(thread: isize) -> u32;
    fn GetThreadContext(thread: isize, context: *mut Context) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn GetCurrentThreadId() -> u32;
    fn GetCurrentProcess() -> isize;
    fn QueryThreadCycleTime(thread: isize, cycles: *mut u64) -> i32;
    fn GetThreadDescription(thread: isize, name: *mut *mut u16) -> i32;
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
    fn ReadProcessMemory(
        process: isize,
        address: *const c_void,
        buffer: *mut c_void,
        size: usize,
        read: *mut usize,
    ) -> i32;
    fn RtlLookupFunctionEntry(pc: u64, base: *mut u64, history: *mut c_void) -> *const c_void;
    fn RtlVirtualUnwind(
        handler_type: u32,
        base: u64,
        pc: u64,
        function: *const c_void,
        context: *mut Context,
        data: *mut *mut c_void,
        frame: *mut u64,
        pointers: *mut c_void,
    ) -> *const c_void;
}

struct Thread {
    handle: isize,
    cycles: u64,
    seen: bool,
}

pub(crate) struct Source {
    threads: HashMap<u32, Thread>,
    rounds: u32,
    ids: Vec<u32>,
}

/// 列出本进程除采样线程外的线程号。
fn thread_ids(out: &mut Vec<u32>) {
    out.clear();
    // SAFETY: 快照句柄用完关闭；entry.size 按结构大小填好。
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(SNAP_THREAD, 0);
        if snapshot == -1 {
            return;
        }
        let (process, own) = (GetCurrentProcessId(), GetCurrentThreadId());
        let mut entry: ThreadEntry = std::mem::zeroed();
        entry.size = std::mem::size_of::<ThreadEntry>() as u32;
        let mut more = Thread32First(snapshot, &mut entry);
        while more != 0 {
            if entry.process == process && entry.thread != own {
                out.push(entry.thread);
            }
            more = Thread32Next(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
}

fn name_of(handle: isize, id: u32) -> String {
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: 成功时系统分配一个以零结尾的字符串，用完释放。
    unsafe {
        if GetThreadDescription(handle, &mut text) >= 0 && !text.is_null() {
            let len = (0..512).take_while(|i| *text.add(*i) != 0).count();
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
            LocalFree(text.cast());
            if !name.is_empty() {
                return name;
            }
        }
    }
    format!("thread-{id}")
}

/// 读本进程内存；地址无效时返回 `None` 而不是崩溃。
fn peek(address: u64) -> Option<u64> {
    let mut value = 0u64;
    let mut read = 0usize;
    // SAFETY: 目标缓冲是 8 字节的局部变量；源地址无效时调用失败。
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const c_void,
            (&raw mut value).cast(),
            8,
            &mut read,
        )
    };
    (ok != 0 && read == 8).then_some(value)
}

/// 从已挂起线程的寄存器走栈，返回帧数。
fn walk(context: &mut Context, out: &mut [usize; MAX_FRAMES]) -> usize {
    let mut count = 0;
    while count < out.len() {
        let pc = context.get(RIP_AT);
        if pc == 0 {
            break;
        }
        out[count] = pc as usize;
        count += 1;
        let mut base = 0u64;
        // SAFETY: 只查展开表；base 是可写的局部变量。
        let function = unsafe { RtlLookupFunctionEntry(pc, &mut base, std::ptr::null_mut()) };
        if function.is_null() {
            // 叶子函数没有展开表：返回地址就在栈顶。
            let sp = context.get(RSP_AT);
            let Some(next) = peek(sp) else { break };
            context.set(RIP_AT, next);
            context.set(RSP_AT, sp + 8);
            continue;
        }
        let mut data = std::ptr::null_mut();
        let mut frame = 0u64;
        // SAFETY: function 与 base 来自同一次查询，context 是挂起线程的寄存器副本。
        unsafe {
            RtlVirtualUnwind(
                0,
                base,
                pc,
                function,
                context,
                &mut data,
                &mut frame,
                std::ptr::null_mut(),
            );
        }
    }
    count
}

impl Source {
    pub(crate) fn new() -> Result<Self, String> {
        Ok(Source {
            threads: HashMap::new(),
            rounds: 0,
            ids: Vec::new(),
        })
    }

    /// 线程列表隔一阵刷新，新线程晚一点进来。
    fn refresh(&mut self) {
        thread_ids(&mut self.ids);
        for thread in self.threads.values_mut() {
            thread.seen = false;
        }
        for id in &self.ids {
            if let Some(thread) = self.threads.get_mut(id) {
                thread.seen = true;
                continue;
            }
            // SAFETY: 打开本进程的线程；失败返回 0。
            let handle = unsafe { OpenThread(ACCESS, 0, *id) };
            if handle != 0 {
                let thread = Thread {
                    handle,
                    cycles: u64::MAX,
                    seen: true,
                };
                self.threads.insert(*id, thread);
            }
        }
        self.threads.retain(|_, t| {
            if !t.seen {
                // SAFETY: 句柄由本结构打开，只关一次。
                unsafe { CloseHandle(t.handle) };
            }
            t.seen
        });
    }

    pub(crate) fn sample(&mut self, mut record: impl FnMut(u64, &dyn Fn() -> String, &[usize])) {
        if self.rounds % 50 == 0 {
            self.refresh();
        }
        self.rounds = self.rounds.wrapping_add(1);
        let mut frames = [0usize; MAX_FRAMES];
        for (id, thread) in &mut self.threads {
            let handle = thread.handle;
            let mut cycles = 0u64;
            // SAFETY: cycles 可写；句柄有查询权限。
            if unsafe { QueryThreadCycleTime(handle, &mut cycles) } == 0 {
                continue;
            }
            let used = cycles.saturating_sub(thread.cycles);
            thread.cycles = cycles;
            if used < BUSY_CYCLES {
                continue;
            }
            let mut context = Context([0; 1232]);
            context.0[FLAGS_AT..FLAGS_AT + 4].copy_from_slice(&CONTEXT_FULL.to_le_bytes());
            // SAFETY: 挂起和恢复成对；之间只读寄存器、查展开表、读栈内存。
            let count = unsafe {
                if SuspendThread(handle) == u32::MAX {
                    continue;
                }
                let count = if GetThreadContext(handle, &mut context) != 0 {
                    walk(&mut context, &mut frames)
                } else {
                    0
                };
                ResumeThread(handle);
                count
            };
            let name = || name_of(handle, *id);
            record(u64::from(*id), &name, &frames[..count]);
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        for thread in self.threads.values() {
            // SAFETY: 句柄由本结构打开，只关一次。
            unsafe { CloseHandle(thread.handle) };
        }
    }
}
