//! 可选的装饰碎块计算场景。只接收局部数据，不接触世界、存档或联机状态。

use std::path::Path;

/// 原型允许的最大活动刚体数。
pub const MAX_BODIES: u32 = 10_000;
/// 每次提交的地形碰撞盒上限。
pub const MAX_BOXES: usize = 32_768;

/// 单个碎块的本地坐标与运动状态。布局与原生适配层的 v1 接口一致。
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Body {
    /// 本场景内的稳定非零编号。
    pub id: u32,
    /// 相对本批碎块参照点的中心，单位格。
    pub center: [f32; 3],
    /// 立方体半边长。
    pub half: f32,
    /// 旋转四元数，依次为 x、y、z、w。
    pub rotation: [f32; 4],
    /// 每秒移动格数。
    pub velocity: [f32; 3],
    /// 每秒转动弧度。
    pub spin: [f32; 3],
}

/// 只读地形的轴对齐碰撞盒。
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Collider {
    /// 局部中心，单位格。
    pub center: [f32; 3],
    /// 各轴半尺寸。
    pub half: [f32; 3],
}

const _: () = assert!(size_of::<Body>() == 60 && size_of::<Collider>() == 24);

impl Body {
    fn valid(&self) -> bool {
        self.id != 0
            && self.half.is_finite()
            && self.half > 0.
            && self.center.iter().all(|v| v.abs() < 65536.)
            && self
                .velocity
                .iter()
                .chain(&self.spin)
                .all(|v| v.is_finite())
            && (0.99..=1.01).contains(&glam::Quat::from_array(self.rotation).length_squared())
    }
}

/// 独占一个本地计算上下文，场景释放后才卸载库。
pub struct Scene {
    native: Option<backend::Context>,
    capacity: u32,
    staging: Vec<Body>,
}

impl Scene {
    /// 实验版只从游戏可执行文件同目录加载随附的原生适配库。
    pub fn installed(capacity: u32) -> Result<Self, String> {
        if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            return Err("当前平台没有碎块计算预览库".into());
        }
        let path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("mw_debris.dll");
        // SAFETY: 显式启用时只信任与游戏一同安装的本地适配库，符号约定见 debris.h。
        unsafe { Self::open(&path, capacity) }
    }

    /// 从指定绝对路径加载场景。
    ///
    /// # Safety
    /// 仅可加载可信的本地库。导出函数必须遵守 v1 签名及数组边界，
    /// 不得在调用结束后保留借用指针或跨接口抛出异常。
    pub unsafe fn open(path: &Path, capacity: u32) -> Result<Self, String> {
        if !path.is_absolute() || !(1..=MAX_BODIES).contains(&capacity) {
            return Err("碎块库需要绝对路径和有效容量".into());
        }
        // SAFETY: 调用方保证库的来源和接口。
        let native = unsafe { backend::Context::open(path, capacity)? };
        Ok(Self {
            native: Some(native),
            capacity,
            staging: Vec::new(),
        })
    }

    /// 提交全量活动列表。整批验证成功才写回，任何失败都销毁场景。
    pub fn step(
        &mut self,
        seconds: f32,
        bodies: &mut [Body],
        boxes: &[Collider],
    ) -> Result<(), String> {
        let Some(mut native) = self.native.take() else {
            return Err("碎块场景已失效".into());
        };
        if !(seconds > 0. && seconds <= 0.05)
            || bodies.len() > self.capacity as usize
            || boxes.len() > MAX_BOXES
            || !bodies.iter().all(Body::valid)
            || !boxes.iter().all(|b| {
                b.center.iter().all(|v| v.is_finite())
                    && b.half.iter().all(|v| v.is_finite() && *v > 0.)
            })
        {
            return Err("碎块场景输入越界".into());
        }
        self.staging.clear();
        self.staging.extend_from_slice(bodies);
        if !native.step(seconds, &mut self.staging, boxes) {
            return Err("碎块计算失败".into());
        }
        if !self
            .staging
            .iter()
            .zip(bodies.iter())
            .all(|(new, old)| new.id == old.id && new.half == old.half && new.valid())
        {
            return Err("碎块结果无效".into());
        }
        bodies.copy_from_slice(&self.staging);
        self.native = Some(native);
        Ok(())
    }
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
mod backend {
    use super::{Body, Collider, Path};
    use libloading::Library;
    use std::ffi::c_void;
    use std::ptr::NonNull;

    type Handle = *mut c_void;
    type Create = unsafe extern "C" fn(u32) -> Handle;
    type Step = unsafe extern "C" fn(Handle, f32, *mut Body, u32, *const Collider, u32) -> u32;
    type Destroy = unsafe extern "C" fn(Handle);

    pub(super) struct Context {
        handle: NonNull<c_void>,
        step: Step,
        destroy: Destroy,
        _library: Library,
    }

    impl Context {
        pub(super) unsafe fn open(path: &Path, capacity: u32) -> Result<Self, String> {
            let error =
                |e: libloading::Error| format!("无法加载碎块适配库 {}：{e}", path.display());
            // SAFETY: 调用方保证库的来源与 ABI。在创建场景前核对所有符号，
            // 并在 Context 的整个生命期内持有库。
            unsafe {
                #[cfg(target_os = "linux")]
                let lib = Library::new(path).map_err(error)?;
                #[cfg(target_os = "windows")]
                let lib = {
                    use libloading::os::windows as win;
                    // 依赖只在主库所在目录和系统目录解析，避免搜索当前工作目录。
                    let flags =
                        win::LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | win::LOAD_LIBRARY_SEARCH_SYSTEM32;
                    Library::from(win::Library::load_with_flags(path, flags).map_err(error)?)
                };
                let create = lib.get::<Create>(b"mw_debris_create_v1").map_err(error)?;
                let step = *lib.get::<Step>(b"mw_debris_step_v1").map_err(error)?;
                let destroy = *lib.get::<Destroy>(b"mw_debris_destroy_v1").map_err(error)?;
                let handle = NonNull::new(create(capacity)).ok_or("无法创建碎块计算场景")?;
                Ok(Self {
                    handle,
                    step,
                    destroy,
                    _library: lib,
                })
            }
        }

        pub(super) fn step(&mut self, dt: f32, bodies: &mut [Body], boxes: &[Collider]) -> bool {
            // SAFETY: 场景由当前线程独占，数组长度已限制，原生库只在本次调用内访问。
            unsafe {
                (self.step)(
                    self.handle.as_ptr(),
                    dt,
                    bodies.as_mut_ptr(),
                    bodies.len() as u32,
                    boxes.as_ptr(),
                    boxes.len() as u32,
                ) == 1
            }
        }
    }

    impl Drop for Context {
        fn drop(&mut self) {
            // SAFETY: 每个成功创建的场景恰好销毁一次，库仍有效。
            unsafe { (self.destroy)(self.handle.as_ptr()) }
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod backend {
    use super::{Body, Collider, Path};

    pub(super) struct Context;

    impl Context {
        pub(super) unsafe fn open(_: &Path, _: u32) -> Result<Self, String> {
            Err("当前平台没有碎块计算预览库".into())
        }

        pub(super) fn step(&mut self, _: f32, _: &mut [Body], _: &[Collider]) -> bool {
            false
        }
    }
}
