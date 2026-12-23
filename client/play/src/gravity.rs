//! 单机统一维度重力表接入：从 `mw_physics::GravityTable` 驱动玩家、掉落物、载具与体素重力方块。

use crate::dimension::DimensionInstance;
use crate::game::VoxelGame;
use mw_physics::{GravityField, GravitySample, GravityTable, UniformGravity};

impl VoxelGame {
    /// 读取本局统一维度重力表。
    #[must_use]
    pub fn gravity_table(&self) -> &GravityTable {
        &self.gravity
    }

    /// 读取指定维度在统一重力表中的重力配置（未登记时回退默认重力）。
    #[must_use]
    pub fn dimension_gravity(&self, dim: &str) -> UniformGravity {
        *self.gravity.get_dimension(dim)
    }

    /// 读取当前活动维度的均匀重力配置。
    #[must_use]
    pub fn active_gravity(&self) -> UniformGravity {
        self.dimension_gravity(self.dims.active().as_str())
    }

    /// 更新指定维度的重力配置，并立即同步该维度的体素物理、车队重力场、大环外层重力与玩家重力。
    pub fn set_dimension_gravity(&mut self, dim: impl Into<String>, field: UniformGravity) {
        let dim = dim.into();
        self.gravity.set_dimension(dim.clone(), field);
        if self.dims.active().as_str() == dim {
            self.sync_active_gravity();
            return;
        }
        let accel = field.sample(&dim, [0.0; 3], 0).accel;
        for (id, inst) in self.dims.parked_mut() {
            if id.as_str() == dim {
                apply_dim_gravity(inst, field, accel);
                break;
            }
        }
    }

    /// 当前活动维度体素物理宿主正在使用的重力加速度向量（格/秒²）。
    #[must_use]
    pub fn voxel_physics_gravity(&self) -> [f64; 3] {
        self.dim.physics.gravity()
    }

    /// 查询当前活动维度车队物理正在采样的重力样本。
    #[must_use]
    pub fn fleet_gravity_sample(&self, at: [f64; 3], time_ms: u64) -> Option<GravitySample> {
        self.dim.spaces.fleet_gravity_sample(at, time_ms)
    }

    /// 把活动维度的重力配置从统一重力表同步到物理宿主、附着空间/车队与玩家配置。
    pub(crate) fn sync_active_gravity(&mut self) {
        let dim = self.dims.active().as_str();
        let field = self.dimension_gravity(dim);
        let accel = field.sample(dim, [0.0; 3], 0).accel;
        apply_dim_gravity(&mut self.dim, field, accel);
        self.player.cfg.gravity = field.magnitude() as f32;
    }

    /// 为新创建或刚登记的维度实例写入统一重力表中的重力配置。
    pub(crate) fn apply_gravity_to_instance(&self, dim: &str, inst: &mut DimensionInstance) {
        let field = self.dimension_gravity(dim);
        let accel = field.sample(dim, [0.0; 3], 0).accel;
        apply_dim_gravity(inst, field, accel);
    }
}

fn apply_dim_gravity(inst: &mut DimensionInstance, field: UniformGravity, accel: [f64; 3]) {
    inst.physics.set_gravity(accel);
    inst.spaces.set_dim_gravity(field);
}
