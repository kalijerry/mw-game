//! 最高档的天空开关，默认用物理大气和分层的云。
//! 环境变量 `MW_AIR` 可退回旧画法作对照：0 都用旧的，1 只换大气、云用旧的。
use mw_graphics::{AirModel, Renderer};

pub(crate) fn apply(gpu: &mut Renderer) {
    /// 进程里只读一次。
    static LEVEL: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    let level = *LEVEL.get_or_init(|| match std::env::var("MW_AIR").as_deref() {
        Ok("0") => 0,
        Ok("1") => 1,
        _ => 2,
    });
    gpu.set_air_model(if level > 0 {
        AirModel::Physical
    } else {
        AirModel::Tuned
    });
    gpu.set_layered_sky(level == 2);
}
