//! 只从应用的固定目录定位桌面组件。
use super::{Call, Handle};
use std::{ffi::c_void, os::windows::ffi::OsStrExt, ptr};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(file: *const u16, unused: Handle, flags: u32) -> Handle;
    fn GetProcAddress(module: Handle, name: *const std::ffi::c_char) -> *const c_void;
    fn FreeLibrary(module: Handle) -> i32;
}

pub(super) struct Library(Handle);
impl Drop for Library {
    fn drop(&mut self) {
        // 句柄来自本模块唯一一次成功的 LoadLibraryExW，晚于设备释放。
        unsafe {
            FreeLibrary(self.0);
        }
    }
}

impl Library {
    pub(super) fn load() -> Result<(Self, Call), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let file = exe
            .parent()
            .ok_or("应用目录不可用")?
            .join("native/mw_native.dll");
        let path: Vec<_> = file.as_os_str().encode_wide().chain([0]).collect();
        // 只查应用固定目录和系统库。没有玩家目录、相对路径或名字搜索。
        let module = unsafe { LoadLibraryExW(path.as_ptr(), ptr::null_mut(), 0x100 | 0x800) };
        if module.is_null() {
            return Err(format!(
                "未能加载本机管线组件，{}",
                std::io::Error::last_os_error()
            ));
        }
        let library = Library(module);
        // 只解析固定 ABI 入口。请求与应答的字节数在双端核对。
        let symbol = unsafe { GetProcAddress(module, c"mw_render_v1".as_ptr()) };
        if symbol.is_null() {
            return Err("本机管线接口版本不匹配".into());
        }
        let call = unsafe { std::mem::transmute::<*const c_void, Call>(symbol) };
        Ok((library, call))
    }
}
