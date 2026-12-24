//! 从 `wheel` 拆出：`apply`。

use super::*;

/// 推进所有车轮，返回压在别的载具上的力。
pub(crate) fn apply(
    wheels: &mut [Wheel],
    f: &mut Frame,
    c: &Controls,
    (mass, push, dt): (f32, f32, f32),
    tune: &Tune,
    cast: impl Fn(Ray, f32) -> Option<Touch>,
) -> Vec<Press> {
    let mut presses = Vec::new();
    let count = wheels.len() as f32;
    let share = mass / count.max(1.0);
    let up = f.turn(Vector::Y);
    let r = tune.wheel_radius;
    // 静止时压下行程的四成。
    let spring = share * tune.gravity / (tune.travel * 0.4);
    let damp = 2.0 * 0.45 * (spring * share).sqrt();
    let speed = f.velocity.dot(f.turn(Vector::new(0.0, 0.0, -1.0)));
    let fwd_axis = f.turn(Vector::new(0.0, 0.0, -1.0));
    // 地面只能顺着自己的法线推。顺着车身推的话，机头翘着停在平地上会被自己的弹簧往后推走，
    // 急刹扎下去的车会被顶住立在那里。
    let bed = bed(wheels).map(|n| f.turn(n));
    // 刹车时最靠前的着地轮子是翻倒的支点，按上一步的着地情况找。
    let feet: Vec<Vector> = (wheels.iter().filter(|w| w.ground))
        .map(|w| f.out(point(mid(w.cell))) - up * (w.droop + r))
        .collect();
    for w in wheels {
        let hub = point(mid(w.cell));
        let at = f.out(hub);
        // 转向支点严格相对于实时质心（前向为 -Z），与 `cell.rs` 约定一致。
        let ahead_com = (at - f.center).dot(fwd_axis);
        let turn = if ahead_com > 0.4 {
            // 越快能打的方向越小，免得一拐就翻。
            c.steer * 0.6 / (1.0 + speed.abs() * 0.07)
        } else {
            0.0
        };
        w.steer += (turn - w.steer).clamp(-3.0 * dt, 3.0 * dt);
        let (s, k) = w.steer.sin_cos();
        let fwd = f.turn(Vector::new(s, 0.0, -k));
        let mut best: Option<(f32, Touch)> = None;
        for i in -RAYS..=RAYS {
            let x = r * 0.96 * i as f32 / RAYS as f32;
            let drop = (r * r - x * x).sqrt();
            let ray = Ray::new(at + fwd * x + up * 0.5, -up);
            let Some(t) = cast(ray, 0.5 + tune.travel + drop) else {
                continue;
            };
            // 射线起点就在墙里：那是撞墙，由车身碰撞处理。
            if t.far <= 0.0 || t.normal.dot(up) < 0.2 {
                continue;
            }
            let droop = t.far - 0.5 - drop;
            if best.as_ref().is_none_or(|b| droop < b.0) {
                best = Some((droop, t));
            }
        }
        let Some((droop, touch)) = best else {
            w.ground = false;
            w.grab = None;
            w.slip = 0.0;
            w.droop += (tune.travel - w.droop) * (dt * 12.0).min(1.0);
            let foot = at - up * (w.droop + r);
            let water_sub = wheel_submerged(f, foot, r);
            if water_sub > 0.0 {
                let wet_center = foot + up * (r * water_sub);
                apply_wheel_water_drag(f, wet_center, r, water_sub, tune.water, (count, dt));
            }
            w.roll += (if c.manned { c.throttle * 14.0 } else { 0.0 }) * dt;
            continue;
        };
        let foot = at - up * (droop + r);
        let water_sub = wheel_submerged(f, foot, r);
        if water_sub > 0.0 {
            let wet_center = foot + up * (r * water_sub);
            apply_wheel_water_drag(f, wet_center, r, water_sub, tune.water, (count, dt));
        }
        let n = touch.normal;
        let v = f.velocity_at(foot) - touch.velocity;
        // 底下也会被带着动：两边一起变，抵消得太猛就会来回抖，按两边的轻重减小。
        let ease = touch.body.map_or(1.0, |(_, m)| m / (m + mass));
        let squash = tune.travel - droop;
        let load =
            (spring * squash - damp * ease * v.dot(up)).clamp(0.0, share * tune.gravity * 5.0);
        let bear = bed.unwrap_or(n) * load;
        f.push_at(bear, at);
        let side = fwd.cross(n).normalize_or_zero();
        let ahead = n.cross(side);
        let (vf, vs) = (v.dot(ahead), v.dot(side));
        let top = tune.wheel_speed;
        let braking = c.brake || (c.manned && c.throttle * vf < -0.5);
        // 抓地力作用在真实轮胎接地点，过弯与加减速自然产生侧倾/侧翻与俯仰载荷转移力矩。
        let hold = foot;
        // 重物堆得高时，同样的力在脚下带来的速度变化大好几倍；不按这个减小，一步就推过头，在原地一直抖。
        let calm = |d: Vector| ease * (2.0 * f.heft(hold, d) / mass).min(1.0);
        let (calm_f, calm_s) = (calm(ahead), calm(side));
        let c_rr = CRR_HARD_ROAD + CRR_WATER_EXTRA * water_sub;
        let drive = if braking {
            let most = tip_limit(&feet, f.center, ahead * vf.signum(), n) * load;
            (-vf * share / dt * 0.5 * calm_f).clamp(-most, most)
        } else {
            let fade = (1.0 - vf * c.throttle.signum() / top).clamp(0.0, 1.0);
            push / count * c.throttle * fade + rolling_resistance(load, vf, c_rr)
        };
        let mut grip = ahead * drive - side * (vs * share / dt * 0.5 * calm_s);
        // 停住以后咬住一个地点，坡上才不会慢慢往下溜。
        let parked = c.brake && touch.body.is_none() && v.length() < 0.6;
        w.grab = parked.then(|| w.grab.unwrap_or(foot));
        if let Some(g) = w.grab {
            let off = foot - g;
            let pull =
                |d: Vector, calm: f32| -d * (share * calm * (off.dot(d) * 400.0 + v.dot(d) * 28.0));
            grip = pull(ahead, calm_f) + pull(side, calm_s);
        }
        let grip_factor = 1.0 - (1.0 - WET_GRIP_MIN_FACTOR) * water_sub;
        let limit = tune.grip * grip_factor * load;
        let ask = grip.length();
        w.slip = if ask > limit { v.length() } else { 0.0 };
        if ask > limit {
            grip *= limit / ask;
            w.grab = None;
        }
        f.push_at(grip, hold);
        if let Some((body, _)) = touch.body {
            presses.push(Press {
                body,
                force: -(bear + grip),
                at: foot,
            });
        }
        w.ground = true;
        w.droop = droop.clamp(-0.45, tune.travel);
        w.roll += vf / r * dt;
    }
    presses
}
