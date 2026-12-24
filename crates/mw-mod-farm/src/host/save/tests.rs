//! `save` 的测试。

use super::*;

/// v3 的内层状态就是现在的去掉末尾：两个温室模块字节和四个字节的温水。
#[test]
fn a_save_from_before_greenhouse_modules_still_loads() {
    let fresh = crate::host::empty_farm(&crate::host::SharedSite::new());
    let inner = fresh.save();
    let mut e = Enc::default();
    e.u32(NO_MODULES_VERSION).bytes(&inner[..inner.len() - 6]);
    e.u32(0);
    assert!(decode(&e.finish(), &fresh).is_ok());
}
