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

    /// 船底蹭着地面：用桨撑着慢慢挪，其余全靠摩擦停下。
    pub(super) fn scrape<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &BoatParams,
        physics: &PhysicsRegistry,
        throttle: f32,
        load: f32,
        dt: f32,
    ) {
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
        self.vel += grip(v, physics, &self.aabb(p), &sole, flat - want, load, dt);
    }

    /// 船体碰撞盒。
    pub fn aabb(&self, p: &BoatParams) -> Aabb {
        Aabb::from_feet(self.pos, p.half_width, p.height)
    }
}
