//! 只供桌面宿主调用。配置和授权不会进入帧输入、联机数据或遥测端口。
use super::{Config, Device, Library, Reply, Span};
use serde_json::Value;
use std::{mem::size_of, ptr};

#[repr(C)]
struct Client<'a> {
    config: Config<'a>,
    profile: Span<'a>,
}

#[repr(C)]
struct Request<'a> {
    input: Span<'a>,
    output: *mut u8,
    capacity: u64,
}

const _: () = assert!(size_of::<Client>() == 56 && size_of::<Request>() == 32);

impl Device {
    pub(crate) fn bind() -> Result<Self, String> {
        let (library, call) = Library::load()?;
        Ok(Self {
            _library: library,
            call,
            host: ptr::null_mut(),
        })
    }

    pub(crate) fn query(&mut self, value: Value) -> Result<Value, String> {
        let bytes = value.to_string();
        let mut result = vec![0u8; 256 * 1024];
        self.invoke(
            9,
            &Request {
                input: Span::of(bytes.as_bytes()),
                output: result.as_mut_ptr(),
                capacity: result.len() as u64,
            },
        )?;
        let end = result.iter().position(|b| *b == 0).ok_or("光影数据过长")?;
        serde_json::from_slice(&result[..end]).map_err(|e| e.to_string())
    }

    pub(crate) fn close(&mut self) -> Result<(), String> {
        if !self.host.is_null() {
            self.invoke(6, &())?;
            self.host = ptr::null_mut();
        }
        Ok(())
    }

    pub(crate) fn activate(
        &mut self,
        window: u64,
        size: [u32; 2],
        flags: u32,
        mask: &[u8],
        profile: &Value,
    ) -> Result<Reply, String> {
        let json = profile.to_string();
        self.close()?;
        let result = self.invoke(
            8,
            &Client {
                config: Config {
                    window,
                    size,
                    flags,
                    reserved: 0,
                    mask: Span::of(mask),
                },
                profile: Span::of(json.as_bytes()),
            },
        )?;
        if result.host.is_null() {
            return Err("光影包没有返回设备".into());
        }
        self.host = result.host;
        Ok(result)
    }

    pub(crate) fn tune(&mut self, profile: &Value) -> Result<Reply, String> {
        let json = profile.to_string();
        self.invoke(10, &Span::of(json.as_bytes()))
    }
}
