//! 窗口操作没能到服务端时的出口。界面已经在本机做了预测，服务端却不知道，下一次下发就会退回去；
//! 这类问题不能悄悄过去：平时写日志，测试台架和无头客户端里直接失败。

use std::sync::atomic::{AtomicBool, Ordering};

static STRICT: AtomicBool = AtomicBool::new(false);

/// 打开严格模式（本进程内不再关闭）：测试台架和无头客户端启动时调用。
pub fn fail_on_lost_ops() {
    STRICT.store(true, Ordering::Relaxed);
}

/// 一条格子操作没有对应的命令。
pub(crate) fn lost(what: std::fmt::Arguments<'_>) {
    eprintln!("联机操作没有发给服务端：{what}");
    assert!(!STRICT.load(Ordering::Relaxed), "联机操作丢失：{what}");
}
