//! 从 `dash` 拆出：`know_craft`、`vehicle_dash`、`inspected_vehicle_dash` 等。

use super::*;

impl Yard {
    /// 记下坐着的这辆是哪一类。
    pub(in super::super) fn know_craft(&mut self, spaces: &Spaces, key: SpaceKey) {
        self.craft.age += 1;
        if self.craft.key == Some(key) && self.craft.age < AGAIN {
            return;
        }
        let Some(space) = spaces.get(key) else { return };
        let craft = classify_craft(&space.cells(), &self.catalog);
        self.craft = Kind {
            key: Some(key),
            age: 0,
            craft,
        };
    }
}

impl VoxelGame {
    /// 坐在载具上时仪表盘显示什么。
    pub fn vehicle_dash(&self) -> Option<Dash> {
        let yard = self.dim.spaces.yard.as_ref()?;
        let key = yard.driving?;
        self.dash_for(yard, key, yard.craft.craft, yard.meter.now)
    }

    /// F3 诊断用：优先返回当前驾驶载具，其次返回准星对准的载具。
    #[must_use]
    pub fn inspected_vehicle_dash(&self) -> Option<Dash> {
        if let Some(d) = self.vehicle_dash() {
            return Some(d);
        }
        let yard = self.dim.spaces.yard.as_ref()?;
        let key = self.dim.spaces.target_key()?;
        let space = self.dim.spaces.spaces.get(key)?;
        let craft = classify_craft(&space.cells(), &yard.catalog);
        self.dash_for(yard, key, craft, Gauge::default())
    }

    pub(super) fn dash_for(
        &self,
        yard: &Yard,
        key: SpaceKey,
        craft: Craft,
        gauge: Gauge,
    ) -> Option<Dash> {
        let pose = yard.fleet.shown(key)?;
        let speed = pose.velocity.iter().map(|v| v * v).sum::<f64>().sqrt() as f32;
        let height = self.clearance(&pose, yard.fleet.bounds(key)?);
        let status = yard.fleet.status(key);
        let need = status.and_then(|s| s.takeoff);
        let grounded = craft == Craft::Plane && height.is_some_and(|h| h < LOW);
        let hint = need.filter(|_| grounded).map(|need| match speed >= need {
            true => DashHint::PullUp,
            false => DashHint::Faster(need),
        });
        let telemetry = status.as_ref().map(DashTelemetry::from_status);
        let attitude = Some(super::super::catalog_view::attitude_from_pose(&pose));
        Some(Dash {
            craft,
            speed,
            height,
            hint,
            gauge,
            telemetry,
            attitude,
        })
    }

    /// 最低处离正下方的地面或水面多高。
    pub(super) fn clearance(&self, pose: &Pose, (lo, hi): ([i32; 3], [i32; 3])) -> Option<f32> {
        let ends = |i: usize, far: bool| f64::from(if far { hi[i] + 1 } else { lo[i] });
        let corners = (0..8).map(|c| {
            let p = std::array::from_fn(|i| ends(i, c >> i & 1 == 1));
            pose.point_out(p)[1]
        });
        let low = corners.fold(f64::MAX, f64::min);
        let mid = pose.point_out(std::array::from_fn(|i| {
            (ends(i, false) + ends(i, true)) / 2.0
        }));
        let [x, _, z] = mid.map(|v| v.floor() as Coord);
        // 轮子会陷进地面一点，从稍高处找起。
        let from = (low + 0.5).floor() as Coord;
        let world = self.dim.streamer.world();
        let floor = (0..DEEP).map(|d| from - coord(d)).find(|&y| {
            let block = world.block(BlockPos::new(x, y, z));
            block.is_some_and(|b| self.registry.is_solid(b) || self.registry.is_liquid(b))
        })?;
        Some((low as f32 - (floor + 1) as f32).max(0.0))
    }
}
