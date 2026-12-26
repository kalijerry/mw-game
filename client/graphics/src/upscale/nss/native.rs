//! 本地推理运行库。仅接受支持多帧安全复用和显式逻辑设备特性协商的版本。
use ash::vk::{self, Handle};
use std::{ffi::c_void, sync::Arc};
use wgpu::{hal::api::Vulkan, *};

#[repr(C)]
#[derive(Default)]
struct Create {
    instance: u64,
    physical: u64,
    device: u64,
    queue: u64,
    family: u32,
    version: u32,
    upload: u64,
    quality: u32,
    width: u32,
    height: u32,
    proc_addr: usize,
    log: usize,
    user: usize,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub(super) struct Slice {
    pub handle: u64,
    pub offset: u64,
    pub size: u64,
}

#[repr(C)]
struct Run {
    input: Slice,
    kpn: Slice,
    temporal: Slice,
    width: u32,
    height: u32,
    scratch: Slice,
}

type Ptr = *mut c_void;
pub(crate) struct Library {
    _file: libloading::Library,
    create: unsafe extern "C" fn(&Create, &mut Ptr, u32) -> u32,
    destroy: unsafe extern "C" fn(Ptr),
    record: unsafe extern "C" fn(Ptr, u64, &Run) -> u32,
    backend: unsafe extern "C" fn(Ptr) -> u32,
    pub(super) matrix: bool,
    pub(super) mid: bool,
}

impl Library {
    pub(super) fn load() -> Result<Self, String> {
        let path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("mw_nss.dll");
        if !path.is_file() {
            return Err("未安装神经采样运行库".into());
        }
        let err = |e: libloading::Error| format!("神经采样运行库不兼容：{e}");
        // SAFETY: 只在用户主动指定实验算法时从游戏目录加载本地构建，函数签名与配套头文件一致。
        unsafe {
            let file = libloading::Library::new(path).map_err(err)?;
            let version = file
                .get::<unsafe extern "C" fn() -> u32>(b"nssDp4aGetVersion\0")
                .map_err(err)?;
            let revision = file
                .get::<unsafe extern "C" fn() -> u32>(b"nssDp4aGetHostRevision\0")
                .map_err(err)?;
            if version() != 1 << 22 || revision() != 1 {
                return Err("神经采样运行库版本不匹配".into());
            }
            Ok(Self {
                create: *file.get(b"nssDp4aCreateHostContext\0").map_err(err)?,
                destroy: *file.get(b"nssDp4aDestroyContext\0").map_err(err)?,
                record: *file.get(b"nssDp4aRecord\0").map_err(err)?,
                backend: *file.get(b"nssDp4aGetBackend\0").map_err(err)?,
                _file: file,
                matrix: false,
                // 游戏菜单只提供轻量档，高档保留给显式指定的对照实验。
                mid: std::env::var("MW_NSS_QUALITY").as_deref() != Ok("high"),
            })
        }
    }
}

pub(super) struct Context {
    library: Arc<Library>,
    device: Device,
    raw: Ptr,
    size: [u32; 2],
}

// SAFETY: 创建后由渲染线程独占，上下文指针不外借，设备和库都活到析构完成。
unsafe impl Send for Context {}

impl Context {
    pub fn new(device: &Device, library: Arc<Library>, size: [u32; 2]) -> Result<Self, String> {
        // SAFETY: 仅在尺寸切换且旧帧完成后同步上传。设备由本模块按运行库要求创建。
        unsafe {
            let hal = device.as_hal::<Vulkan>().ok_or("没有可用的计算设备")?;
            let instance = hal.shared_instance().raw_instance();
            let physical = hal.raw_physical_device();
            let params = Create {
                instance: instance.handle().as_raw(),
                physical: physical.as_raw(),
                device: hal.raw_device().handle().as_raw(),
                queue: hal.raw_queue().as_raw(),
                family: hal.queue_family_index(),
                version: instance
                    .get_physical_device_properties(physical)
                    .api_version,
                width: size[0],
                height: size[1],
                quality: library.mid.into(),
                ..Default::default()
            };
            let mut raw = std::ptr::null_mut();
            let _queue = super::super::native_queue();
            let code = (library.create)(&params, &mut raw, library.matrix.into());
            if code != 0 || raw.is_null() {
                return Err(format!("神经采样初始化失败（{code}）"));
            }
            let backend = (library.backend)(raw);
            eprintln!(
                "NSS {} {}x{} {}",
                if library.mid { "MID" } else { "HIGH" },
                size[0],
                size[1],
                if backend == 1 { "matrix" } else { "dp4a" }
            );
            Ok(Self {
                library,
                device: device.clone(),
                raw,
                size,
            })
        }
    }

    pub fn record(
        &self,
        input: Slice,
        kpn: Slice,
        temporal: Slice,
    ) -> Result<CommandBuffer, String> {
        let params = Run {
            input,
            kpn,
            temporal,
            width: self.size[0],
            height: self.size[1],
            scratch: Slice::default(),
        };
        let mut own = self.device.create_command_encoder(&Default::default());
        // SAFETY: 这个编码器只录原生命令。前后两次屏障同时覆盖库内临时缓冲跨帧复用。
        // 所有外部缓冲均随同尺寸的上下文一起持有，直到最后一次提交完成。
        unsafe {
            let hal = self.device.as_hal::<Vulkan>().ok_or("没有可用的计算设备")?;
            own.as_hal_mut::<Vulkan, _, _>(|e| {
                let cmd = e.ok_or("拿不到计算命令缓冲")?.raw_handle();
                let barrier = || {
                    let access = vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE;
                    let memory = vk::MemoryBarrier::default()
                        .src_access_mask(access)
                        .dst_access_mask(access);
                    let all = vk::PipelineStageFlags::ALL_COMMANDS;
                    hal.raw_device().cmd_pipeline_barrier(
                        cmd,
                        all,
                        all,
                        Default::default(),
                        &[memory],
                        &[],
                        &[],
                    );
                };
                barrier();
                let code = (self.library.record)(self.raw, cmd.as_raw(), &params);
                if code != 0 {
                    return Err(format!("神经采样录制失败（{code}）"));
                }
                barrier();
                Ok::<(), String>(())
            })?;
        }
        Ok(own.finish())
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        let _ = self.device.poll(PollType::wait_indefinitely());
        // SAFETY: 句柄只有一份，运行库在设备销毁前释放内部资源并等待未完成的提交。
        let _queue = super::super::native_queue();
        unsafe { (self.library.destroy)(self.raw) };
    }
}
