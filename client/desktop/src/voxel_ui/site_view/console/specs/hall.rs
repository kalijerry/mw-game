//! 厂房终端、设备组件与发电部件：只登记状态行右侧写什么，其余在 `console/hall.rs` 现拼。

use super::Spec;

const fn page(right: &'static str) -> Spec {
    Spec {
        state: true,
        stored: &[],
        right,
        progress: false,
        choices: &[],
        steppers: &[],
        gauges: &[],
    }
}

pub(super) const PLANT: Spec = page("plant_devices");
pub(super) const PIECE: Spec = page("piece_stations");
pub(super) const PART: Spec = page("part_output");
