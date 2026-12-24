//! 不支持采样的平台。

pub(crate) struct Source;

impl Source {
    pub(crate) fn new() -> Result<Self, String> {
        Err("这个平台还不支持采样（目前支持 x86-64 的 Windows 和 Linux）".into())
    }

    pub(crate) fn sample(&mut self, _record: impl FnMut(u64, &dyn Fn() -> String, &[usize])) {}
}
