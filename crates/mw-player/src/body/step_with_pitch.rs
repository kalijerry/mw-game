//! 从 `body` 拆出：`step_with_pitch`。

use super::*;
use crate::posture::Posture;
use crate::voxel::Surface;

/// 贴着蜂蜜块侧壁下滑时的最大下落速度（格每秒）。
const HONEY_SLIDE_SPEED: f32 = 2.2;
/// 粘液块落地反弹的垂直速度恢复比例。
const SLIME_BOUNCE_RATIO: f32 = 0.85;
/// 低于该速度落到粘液块上不再反复微弹。
const SLIME_BOUNCE_MIN_SPEED: f32 = 1.0;

fn touching_honey<V: VoxelView + ?Sized>(v: &V, pos: DVec3, radius: f32) -> bool {
    let reach = f64::from(radius + 0.06);
    for dy in [0.2, 1.0] {
        for (dx, dz) in [(reach, 0.0), (-reach, 0.0), (0.0, reach), (0.0, -reach)] {
            if v.surface(cell_at(pos + DVec3::new(dx, dy, dz))) == Surface::Honey {
                return true;
            }
        }
    }
    false
}

fn on_slime<V: VoxelView + ?Sized>(v: &V, pos: DVec3, radius: f32) -> bool {
    let r = f64::from(radius) * 0.95;
    for (dx, dz) in [(0.0, 0.0), (r, r), (r, -r), (-r, r), (-r, -r)] {
        let under = cell_at(pos + DVec3::new(dx, -0.05, dz));
        if v.medium(under) == Medium::Solid && v.surface(under) == Surface::Slime {
            return true;
        }
    }
    false
}

impl Body {
    pub fn step_with_pitch<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        c: &PlayerConfig,
        yaw: f32,
        pitch: f32,
        i: &MoveInput,
        dt: f32,
    ) -> StepReport {
        if !self.can_fly {
            self.flying = false;
        }
        if self.flying {
            self.stop_gliding();
            return self.fly_step(v, c, yaw, i, dt);
        }
        let down = v.down();
        let mut rep = StepReport::default();
        let (was_ground, was_liquid) = (self.on_ground, self.in_liquid);
        let (body_med, shallow) = body_liquid(v, self.pos);
        let head_med = liquid_at_medium(v, self.eye());
        self.in_liquid = body_med.is_some();
        self.head_in_liquid = head_med.is_some();
        self.in_lava = body_med == Some(Medium::Lava);
        self.head_in_lava = head_med == Some(Medium::Lava);
        rep.entered_liquid = self.in_liquid && !was_liquid;
        rep.left_liquid = !self.in_liquid && was_liquid;
        let swims = self.in_liquid && !self.in_lava;
        self.update_posture(v, c, i, swims, self.head_in_liquid);

        let (s, co) = yaw.sin_cos();
        let raw = Vec3::new(s, 0.0, -co) * i.forward + Vec3::new(co, 0.0, s) * i.right;
        let amount = raw.length().min(1.0);
        let wish = Vec2::new(raw.x, raw.z).normalize_or_zero();
        let moving = amount > 1e-3;
        let feel = body_med.map(|med| c.liquid_feel(med));
        let allow_sprint = feel.is_none_or(|f| f.allow_sprint);
        let upright = !self.crouching && (!self.prone || self.in_liquid);
        self.sprinting = i.sprint && i.forward > 0.1 && upright && allow_sprint;
        let speed = if let Some(f) = feel {
            swim::horizontal_speed(c, f, self.sprinting, pitch, i, amount)
        } else {
            let base = match (self.posture(), self.sprinting) {
                (Posture::Prone, _) => c.crawl_speed,
                (Posture::Crouching, _) => c.crouch_speed,
                (Posture::Standing, true) => c.sprint_speed,
                (Posture::Standing, false) => c.walk_speed,
            };
            let shallow_scale = if shallow {
                c.shallow_water_speed_scale
            } else {
                1.0
            };
            base * amount * c.speed_scale * c.gear_scale * shallow_scale
        };
        let ladder = climb::ladder_at(v, &self.aabb(c));
        let pressed = i.jump && !self.jump_down;
        let airborne = !self.on_ground && self.coyote <= 0.0;
        self.update_glide_toggle(c, i, airborne, pressed, ladder, &mut rep);
        if self.gliding {
            self.jump_down = i.jump;
            self.buffer = 0.0;
            self.coyote = 0.0;
            self.glide_step(v, c, yaw, pitch, dt, &mut rep);
            return rep;
        }
        let footing = if let Some(f) = feel {
            let at = cell_at(self.pos + DVec3::Y * 0.4);
            Footing::Liquid {
                current: v.current(at) * c.current_push,
                accel: f.accel,
                friction: f.friction,
            }
        } else if self.on_ground {
            let under = cell_at(self.pos - DVec3::Y * 0.05);
            Footing::Ground {
                material: v.material(under),
                speed_scale: c.surface(v.surface(under)).speed,
                normal: Vec3::Y,
                down,
                gravity: c.gravity,
            }
        } else if ladder {
            Footing::Ladder
        } else {
            Footing::Air
        };
        let walk = Walk {
            vel: Vec2::new(self.vel.x, self.vel.z),
            wish,
            speed,
        };
        let (h, contact) = horizontal(c, walk, footing, dt);
        self.contact = contact;
        // 地面分支已在库仑接触求解中计入重力切向分量，其余自由状态继续受水平重力分量驱动。
        let pull = if self.in_liquid || self.on_ground {
            0.0
        } else {
            c.gravity * dt
        };
        self.vel.x = h.x + down.x * pull;
        self.vel.z = h.y + down.z * pull;
        self.jump_down = i.jump;
        self.buffer = if pressed {
            c.jump_buffer
        } else {
            (self.buffer - dt).max(0.0)
        };
        self.coyote = if self.on_ground {
            c.coyote_time
        } else {
            (self.coyote - dt).max(0.0)
        };
        self.repeat = (self.repeat - dt).max(0.0);
        if let Some(f) = feel {
            self.vel.y = swim::step_vertical(
                self.vel.y,
                c,
                f,
                self.sprinting,
                self.head_in_liquid,
                rep.entered_liquid,
                pitch,
                i,
                dt,
            );
        } else if ladder {
            // 一把抓住：掉得再快也先收到下滑速度，然后再缓缓改变。
            let grabbed = self.vel.y.max(-c.climb_speed);
            let want = climb::speed(c, i, self.pushing);
            self.vel.y = toward_f(grabbed, want, c.climb_accel * dt);
        } else {
            let can = !self.prone && (self.on_ground || self.coyote > 0.0) && self.repeat == 0.0;
            if can && (self.buffer > 0.0 || (i.jump && self.on_ground)) {
                self.vel.y = c.jump_speed;
                self.buffer = 0.0;
                self.coyote = 0.0;
                self.repeat = c.jump_repeat;
                self.on_ground = false;
                rep.jumped = true;
            } else {
                self.vel.y = (self.vel.y + down.y * c.gravity * dt).max(-c.terminal_speed);
            }
        }

        // 滑翔：离地下落时限住下落速度、朝视线水平前进，坠落高度从当前位置重新算。
        if let Some((fall, forward)) = c.glide {
            if !was_ground && !self.in_liquid && !ladder && self.vel.y < 0.0 {
                self.vel = Vec3::new(s * forward, self.vel.y.max(-fall), -co * forward);
                self.apex_y = self.pos.y;
            }
        }

        if let Some(max) = c.slow_fall {
            if !was_ground && !self.in_liquid && !ladder && self.vel.y < -max {
                self.vel.y = -max;
                self.apex_y = self.pos.y;
            }
        }

        // 蜂蜜块侧壁缓滑并重置坠落高度。
        if !was_ground
            && !self.in_liquid
            && !ladder
            && self.vel.y < -HONEY_SLIDE_SPEED
            && touching_honey(v, self.pos, c.radius)
        {
            self.vel.y = -HONEY_SLIDE_SPEED;
            self.apex_y = self.pos.y;
        }

        let dy = self.vel.y * dt;
        let ay = sweep(v, &self.aabb(c), 1, f64::from(dy));
        self.pos.y += ay;
        if (ay - f64::from(dy)).abs() > 1e-6 {
            if dy < 0.0 && !was_ground && !self.in_liquid {
                let speed = -self.vel.y;
                if !self.crouching && on_slime(v, self.pos, c.radius) {
                    let bounce = if speed > SLIME_BOUNCE_MIN_SPEED {
                        (speed * SLIME_BOUNCE_RATIO).min(c.terminal_speed)
                    } else {
                        0.0
                    };
                    self.vel.y = bounce;
                    self.apex_y = self.pos.y;
                    rep.landed = Some(Landing { fall: 0.0, speed });
                } else {
                    rep.landed = Some(Landing {
                        fall: (self.apex_y - self.pos.y) as f32,
                        speed,
                    });
                    self.vel.y = 0.0;
                }
            } else {
                self.vel.y = 0.0;
            }
        }

        let h = c.height_of(self.posture());
        let guard = self.crouching && was_ground && !self.in_liquid;
        let can_step = (was_ground || self.in_liquid) && self.vel.y <= 0.0;
        let d = stride(v, self.pos, self.vel, dt);
        let (res, stepped) = move_horizontal(v, c, self.pos, h, d, guard, can_step);
        self.pos = res.pos;
        rep.stepped_up = stepped;
        self.pushing = moving && (res.blocked[0] || res.blocked[1]);
        if res.blocked[0] {
            self.vel.x = 0.0;
        }
        if res.blocked[1] {
            self.vel.z = 0.0;
        }
        if let Some(f) = feel.filter(|_| i.jump && (res.blocked[0] || res.blocked[1])) {
            self.vel.y = self.vel.y.max(f.exit_speed);
        }

        let landed = rep.landed.is_some();
        let can_probe = was_ground || self.in_liquid || ladder || self.vel.y == 0.0;
        self.on_ground = self.vel.y <= 0.0 && can_probe && supported(v, &self.aabb(c), 0.003);
        let held = self.on_ground || landed || self.in_liquid || climb::ladder_at(v, &self.aabb(c));
        self.apex_y = if held {
            self.pos.y
        } else {
            self.apex_y.max(self.pos.y)
        };
        let eye = c.eye_of(self.posture());
        self.eye_height = toward_f(self.eye_height, eye, c.eye_speed * dt);
        let fov = if self.sprinting && moving { 1.0 } else { 0.0 };
        self.fov_boost = toward_f(self.fov_boost, fov, c.fov_rate * dt);
        rep
    }
}
