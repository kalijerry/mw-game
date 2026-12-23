//! 联机载具遥测只读访问：从服务端权威帧镜像读取五大物理中心与告警状态。
//!
//! 远端客户端不运行本地物理求解，直接读取由 [`mw_fleet::Playback`] 缓存的权威快照。
use crate::game::VoxelGame;
use mw_fleet::{PhysicalCenters, Status, VehicleTelemetry};
use mw_space_store::SpaceKey;

impl VoxelGame {
    /// 读取指定载具的权威 [`Status`]（单机取实时物理，联机取服务端下发快照）。
    #[must_use]
    pub fn vehicle_status(&self, key: SpaceKey) -> Option<Status> {
        self.dim.spaces.yard.as_ref()?.fleet.status(key)
    }

    /// 读取指定载具的五大物理中心（CoM / CoL / CoT / CoB / CoD）。
    #[must_use]
    pub fn vehicle_centers(&self, key: SpaceKey) -> Option<PhysicalCenters> {
        self.dim.spaces.yard.as_ref()?.fleet.centers(key)
    }

    /// 读取指定载具的综合遥测快照（空速、迎角、吃水、进水、失速/倾覆预警等）。
    #[must_use]
    pub fn vehicle_telemetry(&self, key: SpaceKey) -> Option<VehicleTelemetry> {
        self.dim.spaces.yard.as_ref()?.fleet.telemetry(key)
    }
}
