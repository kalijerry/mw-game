//! 仅由同目录集成测试编译。独立声明 v1 布局，避免借用被测方的类型掩盖接口偏差。
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

static RELEASES: AtomicU32 = AtomicU32::new(0);

#[repr(C)]
pub struct Body {
    id: u32,
    center: [f32; 3],
    half: f32,
    rotation: [f32; 4],
    velocity: [f32; 3],
    spin: [f32; 3],
}

#[repr(C)]
pub struct Collider {
    center: [f32; 3],
    half: [f32; 3],
}

#[no_mangle]
pub extern "C" fn mw_debris_create_v1(capacity: u32) -> *mut c_void {
    if capacity != 2 {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(capacity)).cast()
}

#[cfg(not(missing_step))]
#[no_mangle]
pub unsafe extern "C" fn mw_debris_step_v1(
    scene: *mut c_void,
    seconds: f32,
    bodies: *mut Body,
    count: u32,
    boxes: *const Collider,
    box_count: u32,
) -> u32 {
    if scene.is_null() || count != 2 || box_count != 1 || bodies.is_null() || boxes.is_null() {
        return 0;
    }
    // SAFETY: 调用方在本次步进期间借出两个可写碎块和一个只读地形盒。
    let [first, second] = unsafe { &mut *bodies.cast::<[Body; 2]>() };
    let floor = unsafe { &*boxes };
    first.center[0] += first.velocity[0] * seconds;
    // 第一项已经变化。用第二项区分正常、部分失败和声称成功但数据损坏的情况。
    match second.id {
        2 => second.center[1] = floor.center[1] + floor.half[1] + second.half,
        3 => return 0,
        4 => second.spin[2] = f32::NAN,
        _ => second.id = first.id,
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn mw_debris_destroy_v1(scene: *mut c_void) {
    // SAFETY: 场景由本库创建，调用方仅在不再使用时交还一次。
    drop(unsafe { Box::from_raw(scene.cast::<u32>()) });
    RELEASES.fetch_add(1, Ordering::Relaxed);
}

#[no_mangle]
pub extern "C" fn test_releases() -> u32 {
    RELEASES.load(Ordering::Relaxed)
}
