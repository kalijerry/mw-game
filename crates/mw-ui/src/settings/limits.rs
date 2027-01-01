//! 画面、视距与线程设置用到的上限和档位。

/// 视距和细节距离的上限（区块）。
pub const MAX_VIEW_CHUNKS: u32 = 64;
/// 视距超过它时，设置页提示内存和加载代价。
pub const HEAVY_VIEW_CHUNKS: u32 = 32;
/// 配置里线程数的上限，只挡住明显写错的值。
pub const MAX_THREADS: u32 = 1024;
/// 帧率上限的档位，最后一档 0 表示不限。
pub const FPS_CAPS: [u32; 9] = [30, 60, 90, 120, 144, 165, 240, 360, 0];
