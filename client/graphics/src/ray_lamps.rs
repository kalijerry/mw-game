//! 游戏打光的可选硬件遮挡粗筛。只在实验设备上分配资源。
use crate::upscale::{self, Method, Source};
use std::sync::atomic::{AtomicBool, Ordering};
use wgpu::*;

pub(crate) mod cube_cache;
mod scene;
pub(crate) use scene::{occlusion_changed, Scene};
use scene::{BLAS_PRIMITIVES, INSTANCES};

const QUERY: Features = Features::EXPERIMENTAL_RAY_QUERY;
const BIND_GROUPS: u32 = 5;

pub(crate) fn enabled(device: &Device) -> bool {
    device.features().contains(QUERY) && device.limits().max_bind_groups >= BIND_GROUPS
}

static REQUESTED: AtomicBool = AtomicBool::new(false);
static LOST: AtomicBool = AtomicBool::new(false);

pub(crate) fn lost_window_device() {
    // 显式实验不改动用户的持久偏好。
    if REQUESTED.load(Ordering::Relaxed) && std::env::var_os("MW_LAMP_RAY_QUERY").is_none() {
        LOST.store(true, Ordering::Release);
    }
}

/// 仅在本次窗口实际启用了硬件查询且发生异常丢失时，提示宿主回退下次启动选项。
pub fn take_lamp_device_loss() -> bool {
    LOST.swap(false, Ordering::AcqRel)
}

/// 桌面启动时，在创建设备之前传入玩家偏好。显式的诊断选项优先。
pub fn set_lamp_ray_query(enabled: bool) {
    REQUESTED.store(enabled, Ordering::Relaxed);
}

pub(crate) fn cube_mode() -> bool {
    std::env::var_os("MW_LAMP_RAY_QUERY").map_or_else(
        || REQUESTED.load(Ordering::Relaxed),
        |v| v == "1" || v == "cache",
    )
}

pub(crate) fn height_range(heights: impl IntoIterator<Item = f32>) -> Option<[f32; 2]> {
    let mut heights = heights.into_iter();
    let start = heights.next()?;
    Some(heights.fold([start, start], |[low, high], y| [low.min(y), high.max(y)]))
}

pub(crate) fn open_device(
    adapter: &Adapter,
    base: &DeviceDescriptor<'_>,
    method: Method,
    compat: bool,
) -> Result<(Device, Queue, Source), RequestDeviceError> {
    if !cube_mode() && std::env::var_os("MW_LAMP_RAY_QUERY").is_none_or(|v| v != "inline") {
        return upscale::open_device(adapter, base, method);
    }
    let info = adapter.get_info();
    let limits = adapter.limits();
    let supported = !compat
        && !matches!(method, Method::XessSr | Method::Nss)
        && info.backend == Backend::Vulkan
        && info.device_type != DeviceType::Cpu
        && adapter.features().contains(QUERY)
        && limits.max_bind_groups >= BIND_GROUPS
        && limits.max_tlas_instance_count >= INSTANCES
        && limits.max_blas_primitive_count >= BLAS_PRIMITIVES
        && limits.max_blas_geometry_count >= 1
        && limits.max_acceleration_structures_per_shader_stage >= 1;
    if supported {
        let desc = DeviceDescriptor {
            required_features: base.required_features | QUERY,
            required_limits: Limits {
                max_bind_groups: BIND_GROUPS,
                max_tlas_instance_count: INSTANCES,
                max_blas_primitive_count: BLAS_PRIMITIVES,
                max_blas_geometry_count: 1,
                max_acceleration_structures_per_shader_stage: 1,
                ..base.required_limits.clone()
            },
            // SAFETY: 实验开关显式申请，几何提交使用经过校验的安全接口。
            experimental_features: unsafe { ExperimentalFeatures::enabled() },
            ..base.clone()
        };
        match upscale::open_device(adapter, &desc, method) {
            Ok(device) => return Ok(device),
            Err(error) => eprintln!("硬件灯光查询设备不可用，沿用体素步进（{error}）"),
        }
    } else {
        eprintln!("硬件灯光查询能力不可用，沿用体素步进");
    }
    upscale::open_device(adapter, base, method)
}
