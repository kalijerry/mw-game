//! 联机镜像的权威遥测缓存合并，使远端客户端无需运行本地物理即可读取五大中心与告警。
use crate::fleet::{Fleet, State};
use crate::seen::VehicleView;
use mw_space_store::SpaceKey;

/// 将服务端随 [`VehicleView`] 下发的遥测快照写入镜像载具状态。
pub(super) fn apply_telemetry(fleet: &mut Fleet, key: SpaceKey, view: &VehicleView) {
    if let Some(berth) = fleet.berths.get_mut(&key) {
        if let State::Mirrored(_, spin) = &mut berth.state {
            if view.telemetry.is_some() {
                spin.telemetry = view.telemetry;
            }
        }
    }
}
