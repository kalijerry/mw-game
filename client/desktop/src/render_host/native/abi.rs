//! 本机二进制边界。所有输入只借到调用结束，回执不持有游戏指针。
use std::{
    ffi::c_void,
    marker::PhantomData,
    mem::{size_of, size_of_val},
    ptr,
};

use mw_scene::delivery::Stamp;

#[repr(C)]
#[derive(Clone, Copy)]
struct Span<'a> {
    ptr: *const c_void,
    len: u64,
    borrow: PhantomData<&'a [u8]>,
}

impl<'a> Span<'a> {
    fn of<T>(v: &'a [T]) -> Self {
        Self {
            ptr: v.as_ptr().cast(),
            len: size_of_val(v) as u64,
            borrow: PhantomData,
        }
    }
}

#[repr(C)]
pub(super) struct Patch<'a> {
    pool: u32,
    offset: u32,
    source: Span<'a>,
}

impl<'a> Patch<'a> {
    pub fn new(pool: u32, word: u32, words: &'a [u32]) -> Self {
        Self {
            pool,
            offset: word * 4,
            source: Span::of(words),
        }
    }
}

#[repr(C)]
struct Config<'a> {
    window: u64,
    size: [u32; 2],
    flags: u32,
    reserved: u32,
    mask: Span<'a>,
}
#[repr(C)]
struct Delta<'a> {
    world: u64,
    sequence: u64,
    patches: Span<'a>,
}
#[repr(C)]
struct Frame<'a> {
    delta: Delta<'a>,
    frame: u64,
    sim_ms: u64,
    capture: u64,
    view: [[f32; 4]; 24],
    objects: Span<'a>,
    hand: Span<'a>,
    ui: Span<'a>,
    lamps: Span<'a>,
}
#[repr(C)]
struct Pixels {
    capture: u64,
    dst: *mut u8,
    capacity: u64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Reply {
    host: *mut c_void,
    pub submitted: u64,
    pub completed: u64,
    pub frame: u64,
    pub world: u64,
    pub sequence: u64,
    pub upload: u64,
    pub gpu_bytes: u64,
    pub capture: u64,
    pub size: [u32; 2],
    pub vendor: u32,
    pub device: u32,
    pub driver: u32,
    pub mode: u32,
    pub flags: u32,
    pub failures: u32,
    pub tiles: [u32; 2],
    pub groups: [u32; 2],
    pub gpu_ms: f32,
    pub submit_ms: f32,
    pub wait_ms: f32,
    pub upload_ms: f32,
    message: [u8; 512],
    pub gpu_frame: u64,
    pub gpu_world: u64,
    pub gpu_serial: u64,
    pub steps: [f32; 8],
    pub drawn: [u32; 2],
    pub acquire_ms: f32,
    pub present_ms: f32,
    pub graph_ms: f32,
    pub plan_ms: f32,
    pub rendered: u32,
    pub storage_limit: u32,
}

const _: () = assert!(
    size_of::<Reply>() == 736
        && size_of::<Config>() == 40
        && size_of::<Delta>() == 32
        && size_of::<Frame>() == 504
        && size_of::<Patch>() == 24
);

impl Reply {
    pub fn message(&self) -> String {
        String::from_utf8_lossy(self.message.split(|&c| c == 0).next().unwrap_or_default()).into()
    }
}

type Handle = *mut c_void;
type Call = unsafe extern "C" fn(u32, u32, Handle, *const c_void, u32, *mut Reply, u32) -> i32;

mod library;
use library::Library;

pub(super) struct Device {
    _library: Library,
    call: Call,
    host: Handle,
}

pub(super) struct Input<'a> {
    pub stamp: Stamp,
    pub changes: &'a [Patch<'a>],
    pub frame: u64,
    pub sim_ms: u64,
    pub capture: u64,
    pub view: [[f32; 4]; 24],
    pub objects: &'a [[u32; 20]],
    pub hand: &'a [u32],
    pub ui: &'a [u32],
    pub lamps: &'a [[f32; 4]],
}

impl Device {
    pub fn open(
        window: u64,
        size: [u32; 2],
        flags: u32,
        mask: &[u8],
    ) -> Result<(Self, Reply), String> {
        let (library, call) = Library::load()?;
        let mut api = Self {
            _library: library,
            call,
            host: ptr::null_mut(),
        };
        let reply = api.invoke(
            1,
            &Config {
                window,
                size,
                flags,
                reserved: 0,
                mask: Span::of(mask),
            },
        )?;
        if reply.host.is_null() {
            return Err("本机管线未返回设备".into());
        }
        api.host = reply.host;
        Ok((api, reply))
    }

    fn invoke<T>(&mut self, op: u32, input: &T) -> Result<Reply, String> {
        // Reply 只含整数、浮点、可空指针和字节。调用期间独占设备和输出缓冲。
        let mut r: Reply = unsafe { std::mem::zeroed() };
        let result = unsafe {
            (self.call)(
                1,
                op,
                self.host,
                ptr::from_ref(input).cast(),
                size_of::<T>() as u32,
                &mut r,
                size_of::<Reply>() as u32,
            )
        };
        if result == 0 {
            Ok(r)
        } else {
            Err(format!("本机管线操作 {op} 失败 ({result}) {}", r.message()))
        }
    }

    pub fn resize(
        &mut self,
        window: u64,
        size: [u32; 2],
        flags: u32,
        mask: &[u8],
    ) -> Result<Reply, String> {
        self.invoke(
            4,
            &Config {
                window,
                size,
                flags,
                reserved: 0,
                mask: Span::of(mask),
            },
        )
    }

    pub fn upload(&mut self, stamp: Stamp, changes: &[Patch<'_>]) -> Result<Reply, String> {
        self.invoke(
            7,
            &Delta {
                world: stamp.world,
                sequence: stamp.sequence,
                patches: Span::of(changes),
            },
        )
    }

    pub fn submit_frame(&mut self, f: Input<'_>) -> Result<Reply, String> {
        self.invoke(
            2,
            &Frame {
                delta: Delta {
                    world: f.stamp.world,
                    sequence: f.stamp.sequence,
                    patches: Span::of(f.changes),
                },
                frame: f.frame,
                sim_ms: f.sim_ms,
                capture: f.capture,
                view: f.view,
                objects: Span::of(f.objects),
                hand: Span::of(f.hand),
                ui: Span::of(f.ui),
                lamps: Span::of(f.lamps),
            },
        )
    }
    pub fn poll_completed(&mut self) -> Result<Reply, String> {
        self.invoke(3, &())
    }

    pub fn pixels(&mut self, capture: u64, pixels: &mut [u8]) -> Result<(), String> {
        self.invoke(
            5,
            &Pixels {
                capture,
                dst: pixels.as_mut_ptr(),
                capacity: pixels.len() as u64,
            },
        )
        .map(|_| ())
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        if !self.host.is_null() {
            let _ = self.invoke(6, &());
        }
    }
}
