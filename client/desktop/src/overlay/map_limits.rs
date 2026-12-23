//! 服务器对地图功能的限制。默认什么都不限。

/// 哪些地图功能被关掉。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MapLimits {
    pub no_minimap: bool,
    pub no_radar: bool,
    pub no_waypoints: bool,
    pub no_caves: bool,
}
