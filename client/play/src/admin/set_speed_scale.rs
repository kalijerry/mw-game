//! 从 `admin` 拆出：`set_speed_scale`、`speed_scale`、`blocked` 等。

use super::*;

impl Drop for VoxelGame {
    fn drop(&mut self) {
        if let Err(e) = self.save() {
            eprintln!("退出时存档失败：{e}");
        }
    }
}

impl VoxelGame {
    /// 移动速度倍率，1 为默认。
    pub fn set_speed_scale(&mut self, k: f32) {
        self.player.cfg.speed_scale = k;
    }

    pub fn speed_scale(&self) -> f32 {
        self.player.cfg.speed_scale
    }

    pub(super) fn blocked(&self, x: Coord, y: Coord, z: Coord) -> bool {
        let solid = |dy| {
            self.block(BlockPos::new(x, y + dy, z))
                .and_then(|b| self.registry.def(b))
                .is_some_and(|d| d.solid)
        };
        solid(0) || solid(1)
    }

    /// 每帧开头调用：等到目的地区块加载好，再把落点抬出方块。
    pub(crate) fn settle_teleport(&mut self) {
        let Some(at) = self.admin.pending else {
            return;
        };
        // 世界以下是虚空：不能把人抬回地面，否则能否摔死取决于区块加载得快不快。
        if at.y < f64::from(crate::life::VOID_Y) {
            self.admin.pending = None;
            self.player.teleport(at);
            return;
        }
        let (Some(x), Some(z)) = (
            mw_world::floor_to_coord(at.x),
            mw_world::floor_to_coord(at.z),
        ) else {
            self.admin.pending = None;
            self.push_boundary_notice(self.dim.simulation.now_ms());
            return;
        };
        let Some(mut y) = mw_world::floor_to_coord(at.y) else {
            self.admin.pending = None;
            return;
        };
        if self.block(BlockPos::new(x, y, z)).is_none() {
            self.player.teleport(at);
            return;
        }
        let top = y + coord(LIFT_MAX);
        while y < top {
            if self.block(BlockPos::new(x, y, z)).is_none()
                || self.block(BlockPos::new(x, y + 1, z)).is_none()
            {
                let next = DVec3::new(at.x, y as f64, at.z);
                self.admin.pending = Some(next);
                self.player.teleport(next);
                return;
            }
            if !self.blocked(x, y, z) {
                break;
            }
            y += 1;
        }
        self.admin.pending = None;
        self.player.teleport(DVec3::new(at.x, y as f64, at.z));
    }
}
