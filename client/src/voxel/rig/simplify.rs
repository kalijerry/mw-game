//! 机器中远两档的自动简化：按实体用途、尺寸、棱数与空心结构裁剪细节，并保住轮廓与状态指示。

use super::crowd::Tier;
use super::{Drum, Form, Group, Solid, SolidUse};
use glam::{Mat4, Vec3, Vec3Swizzles};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// 中档外框允许向内收缩的最大距离（造型单位，16 = 1 格）。
pub const MID_AABB_TOL: f32 = 2.0;
/// 远档外框允许向内收缩的最大距离（造型单位，16 = 1 格）。
pub const FAR_AABB_TOL: f32 = 4.0;

const MID_TRIM_MIN_MID: f32 = 2.5;
const MID_TRIM_MIN_MAX: f32 = 4.0;
const MID_HOLLOW_MIN_RADIUS: f32 = 2.5;
const MID_DRUM_MIN_SIDES: u32 = 6;
const MID_DRUM_MAX_SIDES: u32 = 8;

const FAR_GLOW_MIN_MAX: f32 = 2.0;
const FAR_TRIM_MIN_THIN: f32 = 1.0;
const FAR_TRIM_MIN_MID: f32 = 6.0;
const FAR_TRIM_MIN_MAX: f32 = 8.0;
const FAR_ROD_MIN_MID: f32 = 3.0;
const FAR_ROD_MIN_MAX: f32 = 4.0;
const FAR_DRUM_MAX_SIDES: u32 = 4;

/// 给出某一档位要构建的实体列表；近档零拷贝返回原列表。
pub fn simplify_group(group: &Group, tier: Tier) -> Cow<'_, [Solid]> {
    if tier == Tier::Near || group.solids.is_empty() {
        return Cow::Borrowed(&group.solids);
    }
    let bounds: Vec<(Vec3, Vec3)> = group.solids.iter().map(solid_bounds).collect();
    let mut kept = BTreeSet::new();
    for (idx, (solid, &(lo, hi))) in group.solids.iter().zip(&bounds).enumerate() {
        if keep_solid(solid, hi - lo, tier) {
            kept.insert(idx);
        }
    }
    ensure_non_empty(&group.solids, &bounds, &mut kept);
    ensure_glow(&group.solids, &bounds, &mut kept);
    let tol = match tier {
        Tier::Near => 0.0,
        Tier::Mid => MID_AABB_TOL,
        Tier::Far => FAR_AABB_TOL,
    };
    ensure_bounds(&group.solids, &bounds, tol, &mut kept);

    let out = kept
        .into_iter()
        .map(|idx| simplify_solid(&group.solids[idx], tier))
        .collect();
    Cow::Owned(out)
}

/// 单个实体在组局部坐标里的轴对齐包围盒（考虑 `stretch` 与自身 `turn`）。
pub fn solid_bounds(s: &Solid) -> (Vec3, Vec3) {
    let (lo, hi) = match s.form {
        Form::Box(b) => (
            Vec3::new(b[0].min(b[3]), b[1].min(b[4]), b[2].min(b[5])),
            Vec3::new(b[0].max(b[3]), b[1].max(b[4]), b[2].max(b[5])),
        ),
        Form::Drum(d) => drum_bounds(&d),
    };
    let Some(t) = s.turn else {
        return (lo, hi);
    };
    let pivot = Vec3::from(t.pivot);
    let xf = Mat4::from_translation(pivot)
        * Mat4::from_axis_angle(t.axis.unit(), t.deg.to_radians())
        * Mat4::from_translation(-pivot);
    let xs = [lo.x, hi.x];
    let ys = [lo.y, hi.y];
    let zs = [lo.z, hi.z];
    let mut r_lo = Vec3::splat(f32::INFINITY);
    let mut r_hi = Vec3::splat(f32::NEG_INFINITY);
    for x in xs {
        for y in ys {
            for z in zs {
                let p = xf.transform_point3(Vec3::new(x, y, z));
                r_lo = r_lo.min(p);
                r_hi = r_hi.max(p);
            }
        }
    }
    (r_lo, r_hi)
}

fn drum_bounds(d: &Drum) -> (Vec3, Vec3) {
    let axis = d.axis.unit();
    let (a, b) = (axis.zxy(), axis.yzx());
    let centre = Vec3::from(d.at) * (Vec3::ONE - axis);
    let lo_s = d.span[0].min(d.span[1]);
    let hi_s = d.span[0].max(d.span[1]);
    let ra = d.radius.abs() * d.stretch[0].abs();
    let rb = d.radius.abs() * d.stretch[1].abs();
    let p0 = centre + axis * lo_s - a * ra - b * rb;
    let p1 = centre + axis * hi_s + a * ra + b * rb;
    (p0.min(p1), p0.max(p1))
}

fn sorted_extents(size: Vec3) -> [f32; 3] {
    let mut e = [size.x.max(0.0), size.y.max(0.0), size.z.max(0.0)];
    e.sort_by(f32::total_cmp);
    e
}

fn solid_rank(size: Vec3) -> (f32, f32) {
    let e = sorted_extents(size);
    (e[0] * e[1] * e[2], e[2])
}

fn keep_solid(s: &Solid, size: Vec3, tier: Tier) -> bool {
    if !s.skin.is_empty() {
        return true;
    }
    let ext = sorted_extents(size);
    match tier {
        Tier::Near => true,
        Tier::Mid => {
            if s.glow {
                return true;
            }
            match s.usage {
                Some(SolidUse::Trim) => ext[1] >= MID_TRIM_MIN_MID && ext[2] >= MID_TRIM_MIN_MAX,
                Some(SolidUse::Climb | SolidUse::Other) | None => true,
            }
        }
        Tier::Far => {
            if matches!(s.form, Form::Drum(d) if d.hollow > 0.0) {
                return false;
            }
            if s.usage == Some(SolidUse::Climb) {
                return false;
            }
            if s.glow {
                return ext[2] >= FAR_GLOW_MIN_MAX;
            }
            match s.usage {
                Some(SolidUse::Trim) => {
                    ext[0] >= FAR_TRIM_MIN_THIN
                        && ext[1] >= FAR_TRIM_MIN_MID
                        && ext[2] >= FAR_TRIM_MIN_MAX
                }
                Some(SolidUse::Other) | None => {
                    ext[1] >= FAR_ROD_MIN_MID && ext[2] >= FAR_ROD_MIN_MAX
                }
                Some(SolidUse::Climb) => false,
            }
        }
    }
}

fn simplify_solid(s: &Solid, tier: Tier) -> Solid {
    if !s.skin.is_empty() {
        return s.clone();
    }
    let mut out = s.clone();
    if let Form::Drum(ref mut d) = out.form {
        simplify_drum(d, tier);
    }
    out
}

fn simplify_drum(d: &mut Drum, tier: Tier) {
    match tier {
        Tier::Near => {}
        Tier::Mid => {
            d.sides = d
                .sides
                .div_ceil(2)
                .clamp(MID_DRUM_MIN_SIDES, MID_DRUM_MAX_SIDES)
                .min(d.sides)
                .max(3);
            if d.radius < MID_HOLLOW_MIN_RADIUS {
                d.hollow = 0.0;
            }
        }
        Tier::Far => {
            d.hollow = 0.0;
            d.sides = d.sides.min(FAR_DRUM_MAX_SIDES).max(3);
        }
    }
}

fn best_candidate(solids: &[Solid], bounds: &[(Vec3, Vec3)], only_glow: bool) -> Option<usize> {
    solids
        .iter()
        .enumerate()
        .filter(|(_, s)| !only_glow || s.glow)
        .max_by(|&(ia, sa), &(ib, sb)| {
            let glow_cmp = (sa.glow as u8).cmp(&(sb.glow as u8));
            let ra = solid_rank(bounds[ia].1 - bounds[ia].0);
            let rb = solid_rank(bounds[ib].1 - bounds[ib].0);
            glow_cmp
                .then_with(|| ra.0.total_cmp(&rb.0))
                .then_with(|| ra.1.total_cmp(&rb.1))
                .then_with(|| ib.cmp(&ia))
        })
        .map(|(idx, _)| idx)
}

fn ensure_non_empty(solids: &[Solid], bounds: &[(Vec3, Vec3)], kept: &mut BTreeSet<usize>) {
    if kept.is_empty() {
        if let Some(idx) = best_candidate(solids, bounds, false) {
            kept.insert(idx);
        }
    }
}

fn ensure_glow(solids: &[Solid], bounds: &[(Vec3, Vec3)], kept: &mut BTreeSet<usize>) {
    let orig_has_glow = solids.iter().any(|s| s.glow);
    if !orig_has_glow || kept.iter().any(|&i| solids[i].glow) {
        return;
    }
    if let Some(idx) = best_candidate(solids, bounds, true) {
        kept.insert(idx);
    }
}

fn union_bounds<'a>(iter: impl IntoIterator<Item = &'a (Vec3, Vec3)>) -> (Vec3, Vec3) {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for &(b_lo, b_hi) in iter {
        lo = lo.min(b_lo);
        hi = hi.max(b_hi);
    }
    (lo, hi)
}

fn ensure_bounds(solids: &[Solid], bounds: &[(Vec3, Vec3)], tol: f32, kept: &mut BTreeSet<usize>) {
    if kept.is_empty() {
        return;
    }
    let (orig_lo, orig_hi) = union_bounds(bounds.iter());
    let (mut cur_lo, mut cur_hi) = union_bounds(kept.iter().map(|&i| &bounds[i]));
    for axis in 0..3 {
        if cur_lo[axis] - orig_lo[axis] > tol {
            let pick = (0..solids.len())
                .filter(|i| !kept.contains(i))
                .min_by(|&ia, &ib| {
                    bounds[ia].0[axis]
                        .total_cmp(&bounds[ib].0[axis])
                        .then_with(|| {
                            let ra = solid_rank(bounds[ia].1 - bounds[ia].0);
                            let rb = solid_rank(bounds[ib].1 - bounds[ib].0);
                            rb.0.total_cmp(&ra.0)
                        })
                        .then_with(|| ia.cmp(&ib))
                });
            if let Some(idx) = pick {
                kept.insert(idx);
                cur_lo = cur_lo.min(bounds[idx].0);
                cur_hi = cur_hi.max(bounds[idx].1);
            }
        }
        if orig_hi[axis] - cur_hi[axis] > tol {
            let pick = (0..solids.len())
                .filter(|i| !kept.contains(i))
                .max_by(|&ia, &ib| {
                    bounds[ia].1[axis]
                        .total_cmp(&bounds[ib].1[axis])
                        .then_with(|| {
                            let ra = solid_rank(bounds[ia].1 - bounds[ia].0);
                            let rb = solid_rank(bounds[ib].1 - bounds[ib].0);
                            ra.0.total_cmp(&rb.0)
                        })
                        .then_with(|| ib.cmp(&ia))
                });
            if let Some(idx) = pick {
                kept.insert(idx);
                cur_lo = cur_lo.min(bounds[idx].0);
                cur_hi = cur_hi.max(bounds[idx].1);
            }
        }
    }
}
