//! 最高档的天空开关，读环境变量 `MW_AIR`：1 打开物理大气，2 再打开分层的新云，默认都关。
use mw_graphics::{AirModel, Renderer};

pub(crate) fn apply(gpu: &mut Renderer) {
    /// 进程里只读一次。
    static LEVEL: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    let level = *LEVEL.get_or_init(|| match std::env::var("MW_AIR").as_deref() {
        Ok("1") => 1,
        Ok("2") => 2,
        _ => 0,
    });
    gpu.set_air_model(if level > 0 {
        AirModel::Physical
    } else {
        AirModel::Tuned
    });
    gpu.set_layered_sky(level == 2);
}
