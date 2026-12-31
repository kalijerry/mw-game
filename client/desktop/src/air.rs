//! 最高档用哪套空气：环境变量 `MW_AIR=1` 打开物理大气，默认关。
use mw_graphics::AirModel;

/// 进程里只读一次。
pub(crate) fn from_env() -> AirModel {
    static MODEL: std::sync::OnceLock<AirModel> = std::sync::OnceLock::new();
    *MODEL.get_or_init(|| match std::env::var("MW_AIR").as_deref() {
        Ok("1") => AirModel::Physical,
        _ => AirModel::Tuned,
    })
}
