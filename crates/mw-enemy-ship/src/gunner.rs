//! 射击指挥：解算提前量、按落点修正、选弹和齐射。

use crate::angle::{atan2, flat_len, wrap};
use crate::captain::Memory;
use crate::orders::GunOrder;
use crate::profile::SkillSpec;
use crate::sight::{Contact, Gun, Sight};
use crate::solve::Ballistic;
use mw_gunnery::{sin_cos, Ammo, Angle, Breech, DEGREE};

/// 回转和俯仰差在这以内就开火。
const ON_TARGET: Angle = DEGREE;
/// 这个距离以内穿甲弹打得动，更远用高爆弹。
const AP_RANGE: f64 = 280.0;
/// 目标速度和解算时用的差了这么多（格每秒）就算机动。
const JINK: f64 = 1.5;
/// 机动一次后修正量剩下的比例。
const KEPT_AFTER_JINK: f64 = 0.6;

/// 量落点对仰角有多敏感时抬高的角度。
const PROBE: Angle = 200;
/// 一轮落点最多按差这么多来改（毫度）。
const MOST_OFF: f64 = 3000.0;

/// 对一门炮的解。
struct Lay {
    yaw: Angle,
    pitch: Angle,
}

fn ballistic(gun: &Gun) -> Ballistic {
    let mount = gun.turret.mount;
    Ballistic {
        speed: mount.muzzle_speed(),
        reach: mount.reach(),
        caliber: mount.caliber(),
    }
}

/// 穿甲弹瞄水线附近，高爆弹瞄上层建筑。
fn aim_height(ammo: Ammo) -> f64 {
    match ammo {
        Ammo::Ap => 0.35,
        Ammo::He => 0.6,
    }
}

/// 轴心到瞄准点的水平方向、距离和高差。
fn geometry(
    sight: &Sight,
    gun: &Gun,
    target: &Contact,
    ammo: Ammo,
    lead_s: f64,
) -> ([f64; 2], f64, f64) {
    let own = &sight.own.pose;
    let pivot = own.way_out(gun.turret.mount.pivot());
    let aim = target.relative_point(own.at, aim_height(ammo));
    let to = [0, 1, 2].map(|a| {
        let drift = target.pose.velocity[a] - own.velocity[a];
        aim[a] - pivot[a] + drift * lead_s
    });
    let along = flat_len(to).max(1.0);
    ([to[0] / along, to[2] / along], along, to[1])
}

/// 解出炮塔角度，再偏开 `error`（仰角、方向，毫度）；超出射程或射界为 `None`。
fn solve(sight: &Sight, gun: &Gun, target: &Contact, ammo: Ammo, error: [f64; 2]) -> Option<Lay> {
    let shot = ballistic(gun);
    let spec = gun.turret.mount.caliber().spec();
    let facing = gun.turret.mount.facing().yaw();
    // 明显打不到的一侧不必解弹道。
    let (dir, ..) = geometry(sight, gun, target, ammo, 0.0);
    let rough = sight.own.pose.way_in([dir[0], 0.0, dir[1]]);
    if wrap(atan2(rough[2], rough[0]) - facing).abs() > spec.half_arc + 15 * DEGREE {
        return None;
    }
    let mut lead = 0.0;
    for _ in 0..2 {
        let (_, along, rise) = geometry(sight, gun, target, ammo, lead);
        lead = shot.lay(along, rise)?.1;
    }
    let (dir, along, rise) = geometry(sight, gun, target, ammo, lead);
    let (pitch, _) = shot.lay(along, rise)?;
    let (sin, cos) = sin_cos(pitch + error[0] as Angle);
    let (side_sin, side_cos) = sin_cos(error[1] as Angle);
    // 方向偏差向射向右侧为正（俯视）。
    let flat = [
        dir[0] * side_cos - dir[1] * side_sin,
        dir[1] * side_cos + dir[0] * side_sin,
    ];
    let world = [flat[0] * cos, sin, flat[1] * cos];
    let local = sight.own.pose.way_in(world);
    let yaw = wrap(atan2(local[2], local[0]) - facing);
    let pitch = atan2(local[1], flat_len(local));
    let in_arc = (-spec.half_arc..=spec.half_arc).contains(&yaw)
        && (spec.min_pitch..=spec.max_pitch).contains(&pitch);
    in_arc.then_some(Lay { yaw, pitch })
}

/// 看目标有没有机动，再按落点改修正量。
pub(crate) fn correct(
    memory: &mut Memory,
    sight: &Sight,
    target: &Contact,
    skill: &SkillSpec,
    seed: u64,
) {
    let v = target.pose.velocity;
    match memory.target_velocity {
        Some(last) if flat_len([v[0] - last[0], 0.0, v[2] - last[2]]) > JINK => {
            // 解算被甩开：攒的修正打折，还要重新估一次。
            memory.jinks += 1;
            memory.target_velocity = Some(v);
            let errors = [skill.range_error, skill.across_error];
            for (axis, error) in errors.into_iter().enumerate() {
                let slip = noise(seed, u64::MAX - 1, memory.jinks, axis as u64);
                memory.correction[axis] = memory.correction[axis] * KEPT_AFTER_JINK + slip * error;
            }
        }
        Some(_) => {}
        None => memory.target_velocity = Some(v),
    }
    let misses = off_target(sight, target);
    // 同一批里有命中，说明偏得不多，少改一些。
    let step = skill.correction / sight.falls.len().max(1) as f64;
    for (correction, miss) in memory.correction.iter_mut().zip(misses) {
        *correction -= miss * step;
    }
}

/// 这批落空的弹合起来偏了多少：仰角和方向，毫度。
fn off_target(sight: &Sight, target: &Contact) -> [f64; 2] {
    let mut sum = [0.0; 2];
    let Some(gun) = sight.own.guns.first() else {
        return sum;
    };
    if sight.falls.iter().all(|f| f.hit) {
        return sum;
    }
    let shot = ballistic(gun);
    let ammo = gun.turret.chambered().map_or(Ammo::Ap, |r| r.ammo);
    let (dir, along, rise) = geometry(sight, gun, target, ammo, 0.0);
    let Some((pitch, _)) = shot.lay(along, rise) else {
        return sum;
    };
    let pivot = sight.own.pose.way_out(gun.turret.mount.pivot());
    for fall in sight.falls.iter().filter(|f| !f.hit) {
        let at = fall.at.from_origin(sight.own.pose.at);
        let to = [0, 1, 2].map(|a| at[a] - pivot[a]);
        // 打得正的弹越过瞄准高度后还会飞一段才落水，和这个“本该落在哪”比。
        let (Some(expect), Some(higher)) = (
            shot.fall_range(pitch, to[1]),
            shot.fall_range(pitch + PROBE, to[1]),
        ) else {
            continue;
        };
        let long = to[0] * dir[0] + to[2] * dir[1] - expect;
        let per_degree = (higher - expect).max(0.5) / f64::from(PROBE);
        sum[0] += (long / per_degree).clamp(-MOST_OFF, MOST_OFF);
        let across = to[2] * dir[0] - to[0] * dir[1];
        sum[1] += f64::from(atan2(across, along)).clamp(-MOST_OFF, MOST_OFF);
    }
    sum
}

/// 给每门炮下指令。
pub(crate) fn man(
    memory: &mut Memory,
    sight: &Sight,
    target: &Contact,
    skill: &SkillSpec,
    seed: u64,
) -> Vec<GunOrder> {
    let distance = flat_len(target.relative_point(sight.own.pose.at, 0.5));
    let wanted = if distance <= AP_RANGE {
        Ammo::Ap
    } else {
        Ammo::He
    };
    let mut orders = Vec::new();
    let mut ready = Vec::new();
    let mut pending = false;
    for gun in sight.own.guns {
        let stock = |ammo| match ammo {
            Ammo::Ap => gun.ap,
            Ammo::He => gun.he,
        };
        let other = match wanted {
            Ammo::Ap => Ammo::He,
            Ammo::He => Ammo::Ap,
        };
        let pick = [wanted, other].into_iter().find(|a| stock(*a) > 0);
        let chambered = gun.turret.chambered().map(|r| r.ammo);
        let Some(ammo) = chambered.or(pick) else {
            continue;
        };
        let shots = memory.shots.get(&gun.id).copied().unwrap_or(0);
        let roll = |axis: u64| noise(seed, gun.id.0, u64::from(shots), axis) * skill.scatter;
        let error = [0, 1].map(|a| memory.bias[a] + roll(a as u64) + memory.correction[a]);
        let lay = solve(sight, gun, target, ammo, error);
        if let Some(Lay { yaw, pitch }) = lay {
            orders.push(GunOrder::Aim {
                turret: gun.id,
                yaw,
                pitch,
            });
        }
        match gun.turret.breech {
            Breech::Empty => {
                if let Some(ammo) = pick {
                    orders.push(GunOrder::Load(gun.id, ammo));
                    pending |= lay.is_some();
                }
            }
            // 装好的弹种不合适且库里有合适的，退了重装。
            Breech::Loaded(loaded) if Some(loaded) != pick && pick == Some(wanted) => {
                orders.push(GunOrder::Unload(gun.id));
                orders.push(GunOrder::Load(gun.id, wanted));
                pending |= lay.is_some();
            }
            Breech::Loaded(_) => {
                let Some(lay) = lay else { continue };
                if wrap(lay.yaw - gun.turret.yaw).abs() <= ON_TARGET
                    && (lay.pitch - gun.turret.pitch).abs() <= ON_TARGET
                {
                    ready.push(gun.id);
                } else {
                    pending = true;
                }
            }
            Breech::Loading { .. } => pending |= lay.is_some(),
        }
    }
    if ready.is_empty() {
        memory.salvo_since = None;
        return orders;
    }
    let since = *memory.salvo_since.get_or_insert(sight.now_ms);
    if !pending || sight.now_ms.saturating_sub(since) >= skill.salvo_wait_ms {
        memory.salvo_since = None;
        // 开火排在转向前面：弹按现在已经对准的角度出膛。
        let fire: Vec<_> = ready.iter().map(|id| GunOrder::Fire(*id)).collect();
        for id in ready {
            *memory.shots.entry(id).or_default() += 1;
        }
        orders.splice(0..0, fire);
    }
    orders
}

/// `[-1, 1]` 的确定性噪声。
pub(crate) fn noise(seed: u64, a: u64, b: u64, c: u64) -> f64 {
    let mut x = seed;
    for v in [a, b, c] {
        x = x.wrapping_add(v).wrapping_add(0x9e37_79b9_7f4a_7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
    }
    (x >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}
