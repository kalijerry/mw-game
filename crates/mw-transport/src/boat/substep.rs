//! 从 `boat` 拆出：`substep`、`row`、`scrape` 等。

use super::*;

impl Boat {
    pub(super) fn substep<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &BoatParams,
        physics: &PhysicsRegistry,
        d: BoatDrive,
        dt: f32,
    ) {
        let sunk = self.water_surface(v).map_or(0.0, |top| {
            ((f64::from(top) - self.pos.y) as f32).clamp(0.0, p.height)
        });
        // 船身有多少泡在水里：桨和水阻按它打折，到吃水线就算全泡着。
        let wet = (sunk / p.draft).min(1.0);
        if wet > 0.0 || self.grounded {
            self.yaw = (self.yaw + d.turn.clamp(-1.0, 1.0) * p.turn_rate * dt)
                .rem_euclid(std::f32::consts::TAU);
        }
        let throttle = d.throttle.clamp(-1.0, 1.0);
        if wet > 0.0 {
            self.row(v, p, throttle, wet, dt);
        }
        let lift = p.gravity * sunk / p.draft;
        if self.grounded {
            self.scrape(v, p, physics, throttle, p.gravity - lift, dt);
        }

        // 竖直：重力、浮力和上下晃的水阻。位移取前后速度的平均，自由落体不带积分误差。
        let before = self.vel.y;
        self.vel.y = (before + (lift - p.gravity) * dt) / (1.0 + p.heave_drag * wet * dt);
        self.vel.y = self.vel.y.max(-MAX_FALL);
        let dy = f64::from((before + self.vel.y) * 0.5 * dt);
        let got = sweep(v, &self.aabb(p), 1, dy);
        self.pos.y += got;
        let hit = (got - dy).abs() > 1e-6;
        self.grounded = hit && dy < 0.0;
        if hit {
            self.vel.y = 0.0;
        }

        for axis in [0, 2] {
            let want = f64::from(self.vel[axis] * dt);
            let got = sweep(v, &self.aabb(p), axis, want);
            self.pos[axis] += got;
            if (got - want).abs() > 1e-5 {
                self.vel[axis] = 0.0;
            }
        }
    }

    /// 桨的推力和水阻。水阻看的是相对水流的速度，所以静止的船会被水带走。
    pub(super) fn row<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &BoatParams,
        throttle: f32,
        wet: f32,
        dt: f32,
    ) {
        let flow = v.current(cell_at(self.pos + DVec3::Y * 0.01));
        let flow = Vec3::new(flow.x, 0.0, flow.y);
        let ahead = self.heading();
        let side = Vec3::new(-ahead.z, 0.0, ahead.x);
        let rel = self.vel - flow;
        let along = rel.dot(ahead);
        let push = p.thrust(throttle, along) * wet;
        let drag = (p.drag + p.wave_drag() * along.abs()) * wet;
        let along = (along + push * dt) / (1.0 + drag * dt);
        let across = rel.dot(side) / (1.0 + p.side_drag * wet * dt);
        self.vel = (flow + ahead * along + side * across).with_y(self.vel.y);
    }

    /// 船体蹭着地面：冰面推桨进入高速滑行干线，松手或普通陆地统一走库仑摩擦。
    pub(super) fn scrape<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &BoatParams,
        physics: &PhysicsRegistry,
        throttle: f32,
        load: f32,
        dt: f32,
    ) {
        let body = self.aabb(p);
        if throttle != 0.0 && load > 0.0 {
            if let Some(ice_cap) =
                crate::ground::under(v, &body).and_then(|mat| match mat.as_str() {
                    "base:ice" => Some(p.ice_speed),
                    "base:pack_ice" => Some(p.pack_ice_speed),
                    "base:blue_ice" => Some(p.blue_ice_speed),
                    _ => None,
                })
            {
                self.skate(p, throttle, ice_cap, dt);
                return;
            }
        }
        let flat = self.vel.with_y(0.0);
        let goal = self.heading() * (throttle * p.land_speed);
        let want = if throttle == 0.0 {
            Vec3::ZERO
        } else {
            flat + (goal - flat).clamp_length_max(p.accel * dt)
        };
        let sole = Sole {
            id: "base:boat_hull",
            def: p.hull,
        };
        self.vel += grip(v, physics, &body, &sole, flat - want, load, dt);
    }

    fn skate(&mut self, p: &BoatParams, throttle: f32, cap: f32, dt: f32) {
        let ahead = self.heading();
        let side = Vec3::new(-ahead.z, 0.0, ahead.x);
        let flat = self.vel.with_y(0.0);
        let mut along = flat.dot(ahead);
        let push = if throttle >= 0.0 {
            throttle * p.ice_accel
        } else {
            throttle * p.back_accel
        };
        let target = if throttle >= 0.0 {
            throttle * cap
        } else {
            throttle * (cap * 0.3).max(p.reverse_speed)
        };
        let drag = p.ice_drag;
        let next = (along + push * dt) / (1.0 + drag * dt);
        along = if throttle >= 0.0 {
            if along <= target {
                next.min(target)
            } else {
                along / (1.0 + drag * dt)
            }
        } else if along >= target {
            next.max(target)
        } else {
            along / (1.0 + drag * dt)
        };
        let across = flat.dot(side) / (1.0 + p.ice_side_grip * dt);
        self.vel = (ahead * along + side * across).with_y(self.vel.y);
    }

    /// 船体碰撞盒。
    pub fn aabb(&self, p: &BoatParams) -> Aabb {
        Aabb::from_feet(self.pos, p.half_width, p.height)
    }
}
