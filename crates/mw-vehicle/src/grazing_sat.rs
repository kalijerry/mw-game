//! 扫掠 OBB-AABB 分离轴检验与局部实体子盒查询（供 [`crate::grazing`] 使用）。
use rapier3d::parry::bounding_volume::Aabb;
use rapier3d::prelude::{Collider, IVector, Pose, Vector};

/// 判定内部相交时对活动子盒缩去的无穷小容差（格），使精确共面擦过不计为内部穿透。
pub(crate) const GRAZE_EPS: f32 = 2.0e-4;
/// 接触点局部相邻实体子盒的查找半径（格）。
const BOX_SEARCH_PAD: f32 = 0.06;
/// 局部法线最大轴分量不低于此值时视为面法线（偏离坐标轴 <= 11.5°）。
const FACE_ALIGN_COS: f32 = 0.98;

pub(crate) fn is_face_aligned(n: Vector) -> bool {
    n.x.abs().max(n.y.abs()).max(n.z.abs()) >= FACE_ALIGN_COS
}

/// 判断将源子盒沿面法线推进 `shift` 后，是否与目标碰撞体的实心子盒严格重叠。
pub(crate) fn face_overlaps(
    target: &Collider,
    sources: &[(Vector, Vector)],
    rel_pose: Pose,
    shift: Vector,
    scratch: &mut Vec<(Vector, Vector)>,
) -> bool {
    let shifted = Pose::from_parts(rel_pose.translation + shift, rel_pose.rotation);
    for &(lo, hi) in sources {
        let Some(aabb) = swept_shrunk_aabb(lo, hi, shifted, Vector::ZERO, None) else {
            continue;
        };
        boxes_in_aabb(target, aabb, scratch);
        if scratch.iter().any(|&(tlo, thi)| {
            swept_obb_overlaps_aabb(tlo, thi, lo, hi, shifted, Vector::ZERO).is_some()
        }) {
            return true;
        }
    }
    false
}

/// 缩去 [`GRAZE_EPS`] 的子盒 2 在碰撞体 1 局部空间中沿 `disp1` 与终态旋转的扫掠包围盒。
pub(crate) fn swept_shrunk_aabb(
    lo2: Vector,
    hi2: Vector,
    pos12: Pose,
    disp1: Vector,
    pos12_end: Option<Pose>,
) -> Option<Aabb> {
    let e2 = (hi2 - lo2) * 0.5 - Vector::splat(GRAZE_EPS);
    if e2.x <= 0.0 || e2.y <= 0.0 || e2.z <= 0.0 {
        return None;
    }
    let c2 = (lo2 + hi2) * 0.5;
    let bounds = |pose: Pose| -> (Vector, Vector) {
        let c = pose * c2;
        let h = (pose.rotation * Vector::X).abs() * e2.x
            + (pose.rotation * Vector::Y).abs() * e2.y
            + (pose.rotation * Vector::Z).abs() * e2.z;
        (c - h, c + h)
    };
    let (lo0, hi0) = bounds(pos12);
    let (mut mins, mut maxs) = (lo0.min(lo0 + disp1), hi0.max(hi0 + disp1));
    if let Some(p_end) = pos12_end {
        let (lo_e, hi_e) = bounds(p_end);
        mins = mins.min(lo_e);
        maxs = maxs.max(hi_e);
    }
    Some(Aabb::new(mins, maxs))
}

/// 按固定坐标序收集碰撞体局部空间中与 `aabb` 严格相交的实心子盒 `[lo, hi]`。
pub(crate) fn boxes_in_aabb(co: &Collider, aabb: Aabb, out: &mut Vec<(Vector, Vector)>) {
    out.clear();
    if let Some(comp) = co.shape().as_compound() {
        for (pose, shape) in comp.shapes() {
            let local_aabb = Aabb::new(aabb.mins - pose.translation, aabb.maxs - pose.translation);
            shape_boxes_in_aabb(&**shape, pose.translation, local_aabb, aabb, out);
        }
        return;
    }
    shape_boxes_in_aabb(co.shape(), Vector::ZERO, aabb, aabb, out);
}

fn shape_boxes_in_aabb(
    shape: &dyn rapier3d::prelude::Shape,
    offset: Vector,
    local_aabb: Aabb,
    world_aabb: Aabb,
    out: &mut Vec<(Vector, Vector)>,
) {
    let Some(vox) = shape.as_voxels() else {
        let b = shape.compute_local_aabb();
        let (mins, maxs) = (b.mins + offset, b.maxs + offset);
        if mins.x <= world_aabb.maxs.x
            && maxs.x >= world_aabb.mins.x
            && mins.y <= world_aabb.maxs.y
            && maxs.y >= world_aabb.mins.y
            && mins.z <= world_aabb.maxs.z
            && maxs.z >= world_aabb.mins.z
        {
            out.push((mins, maxs));
        }
        return;
    };
    let sz = vox.voxel_size();
    if sz.x <= 0.0 || sz.y <= 0.0 || sz.z <= 0.0 {
        return;
    }
    let eps = 1e-5;
    let lo = IVector::new(
        ((local_aabb.mins.x + eps) / sz.x).floor() as i32,
        ((local_aabb.mins.y + eps) / sz.y).floor() as i32,
        ((local_aabb.mins.z + eps) / sz.z).floor() as i32,
    );
    let hi = IVector::new(
        ((local_aabb.maxs.x - eps) / sz.x).floor() as i32,
        ((local_aabb.maxs.y - eps) / sz.y).floor() as i32,
        ((local_aabb.maxs.z - eps) / sz.z).floor() as i32,
    );
    for x in lo.x..=hi.x {
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                if vox
                    .voxel_state(IVector::new(x, y, z))
                    .is_some_and(|s| !s.is_empty())
                {
                    let min =
                        Vector::new(x as f32 * sz.x, y as f32 * sz.y, z as f32 * sz.z) + offset;
                    out.push((min, min + sz));
                }
            }
        }
    }
}

/// 按固定坐标序收集碰撞体局部空间中紧邻 `p` 的实心子盒。
pub(crate) fn local_boxes_near(co: &Collider, p: Vector, out: &mut Vec<(Vector, Vector)>) {
    let pad = Vector::splat(BOX_SEARCH_PAD);
    boxes_in_aabb(co, Aabb::new(p - pad, p + pad), out);
}

/// 精确扫掠 OBB-AABB 分离轴检验：判断缩去 [`GRAZE_EPS`] 的子盒 2 沿 `disp1` 在 `t ∈ [0, 1]`
/// 内是否与子盒 1 严格内部相交；相交时返回首次进入时刻 `t_min` 与入面法线（1 指向 2）。
pub(crate) fn swept_obb_overlaps_aabb(
    lo1: Vector,
    hi1: Vector,
    lo2: Vector,
    hi2: Vector,
    pos12: Pose,
    disp1: Vector,
) -> Option<(f32, Vector)> {
    let (c1, e1) = ((lo1 + hi1) * 0.5, (hi1 - lo1) * 0.5);
    let e2 = ((hi2 - lo2) * 0.5 - Vector::splat(GRAZE_EPS)).max(Vector::ZERO);
    let c2 = pos12 * ((lo2 + hi2) * 0.5);
    let u2 = [
        pos12.rotation * Vector::X,
        pos12.rotation * Vector::Y,
        pos12.rotation * Vector::Z,
    ];
    let aligned = u2
        .iter()
        .all(|u| u.x.abs().max(u.y.abs()).max(u.z.abs()) >= 1.0 - 1e-4);

    let mut axes = [Vector::ZERO; 15];
    (axes[0], axes[1], axes[2]) = (Vector::X, Vector::Y, Vector::Z);
    let mut n_axes = 3;
    if !aligned {
        for &u in &u2 {
            axes[n_axes] = u;
            n_axes += 1;
        }
        for &a1 in &[Vector::X, Vector::Y, Vector::Z] {
            for &a2 in &u2 {
                let c = a1.cross(a2);
                if c.length_squared() > 1e-8 {
                    axes[n_axes] = c.normalize();
                    n_axes += 1;
                }
            }
        }
    }

    let (mut t_min, mut t_max, mut entry_axis) = (0.0f32, 1.0f32, Vector::ZERO);
    let d0 = c2 - c1;
    for &a in &axes[..n_axes] {
        let r1 = e1.x * a.x.abs() + e1.y * a.y.abs() + e1.z * a.z.abs();
        let r2 = e2.x * u2[0].dot(a).abs() + e2.y * u2[1].dot(a).abs() + e2.z * u2[2].dot(a).abs();
        let (r, p0, v) = (r1 + r2, d0.dot(a), disp1.dot(a));
        if v.abs() < 1e-8 {
            if p0.abs() > r {
                return None;
            }
        } else {
            let (t0, t1, sign) = if v > 0.0 {
                ((-r - p0) / v, (r - p0) / v, -1.0f32)
            } else {
                ((r - p0) / v, (-r - p0) / v, 1.0f32)
            };
            if t0 > t_min {
                t_min = t0;
                entry_axis = a * sign;
            }
            t_max = t_max.min(t1);
            if t_min > t_max {
                return None;
            }
        }
    }
    Some((t_min, entry_axis))
}
