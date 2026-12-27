//! 世界里的打靶点和磁阱。
//!
//! 打靶点收到束就攒反物质，攒到的份数放进够得着的磁阱（近的先放，都满了就丢掉）。磁阱旁边一个
//! 配电柜是主供电，两个算双路；供电全断或失冷时吃后备电，吃完安全排空，不损坏任何方块。
//! 按整秒游戏时间结算，和推进快慢无关。束流和深冷由宿主按位置给。规则见 `mw-antimatter`。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod dock;
mod save;
mod site;

pub use dock::DockView;
pub use site::{AntimatterSite, Cell, TrapView, Utilities};

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "antimatter",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["antimatter"],
    domains: &[],
};
