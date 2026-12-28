//! 权威服务端统一维度重力表接入：驱动各维度的体素物理、车队重力场、大环外层重力、掉落物与移动核验。

use super::AuthorityState;
#[cfg(test)]
use mw_physics::GravityTable;
use mw_physics::{GravityField, UniformGravity};

impl AuthorityState {
    /// 读取本服统一维度重力表。
    #[cfg(test)]
    pub(in crate::authority) fn gravity_table(&self) -> &GravityTable {
        &self.motion.gravity
    }

    /// 读取指定维度在统一重力表中的均匀重力配置（未登记时回退主世界默认重力）。
    pub(in crate::authority) fn dimension_gravity(&self, dim: &str) -> UniformGravity {
        *self.motion.gravity.get_dimension(dim)
    }

    /// 读取当前运行维度的均匀重力配置。
    pub(in crate::authority) fn cur_dim_gravity(&self) -> UniformGravity {
        self.dimension_gravity(self.route.cur_dim.as_str())
    }

    /// 读取当前运行维度的惯性系重力加速度向量（格/秒²）。
    pub(in crate::authority) fn cur_dim_gravity_accel(&self) -> [f64; 3] {
        let dim = self.route.cur_dim.as_str();
        self.cur_dim_gravity().sample(dim, [0.0; 3], 0).accel
    }

    /// 更新指定维度的重力配置，并同步对应运行态或停放维度的体素物理、附着空间/车队与掉落场。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn set_dimension_gravity(
        &mut self,
        dim: impl Into<String>,
        field: UniformGravity,
    ) {
        let dim = dim.into();
        self.motion.gravity.set_dimension(dim.clone(), field);
        let accel = field.sample(&dim, [0.0; 3], 0).accel;
        if self.route.cur_dim.as_str() == dim {
            self.wildlife.set_gravity(accel);
            self.decks.set_dim_gravity(field);
            self.space_drops.set_dim_gravity(accel);
            return;
        }
        for (id, slot) in &mut self.route.parked {
            if id.as_str() == dim {
                slot.wildlife.set_gravity(accel);
                slot.decks.set_dim_gravity(field);
                slot.space_drops.set_dim_gravity(accel);
                break;
            }
        }
    }
}
