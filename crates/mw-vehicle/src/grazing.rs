//! 扫掠体素相交校验：剔除推测接触在方块外露棱边/角上制造的幽灵接触，
//! 并在非零距离斜向棱边推测接触上对齐真实入面法线，避免装配方块与无核心下落体擦边卡滞。
use crate::grazing_sat::{
    boxes_in_aabb, face_overlaps, is_face_aligned, local_boxes_near, swept_obb_overlaps_aabb,
    swept_shrunk_aabb, GRAZE_EPS,
};
use rapier3d::prelude::{
    ContactModificationContext, ModifiableContacts, PhysicsHooks, Pose, RigidBody, Rotation, Vector,
};

/// 已有穿透深于此值的接触视为真实活跃穿透，走快速通道直接保留。
const PENETRATION_KEEP: f32 = 1.0e-4;
/// 沿相对运动方向保留与 Rapier 默认推测距离一致的余量（格）。
const PREDICTION_PAD: f32 = 0.02;
/// 斜向推测接触原法线与真实扫掠入面法线夹角过大（cos < 0.85）时对齐至真实入面法线。
const NORMAL_ALIGN_COS: f32 = 0.85;

/// 在求解器消费接触前过滤非穿透幽灵棱边接触的钩子。
pub(crate) struct GrazingContactHook {
    pub dt: f32,
    pub gravity: Vector,
}

impl GrazingContactHook {
    /// 预测本物理步计入重力与外力/外力矩后的线速度与角速度。
    fn predicted_vels(&self, rb: Option<&RigidBody>) -> (Vector, Vector) {
        let Some(rb) = rb else {
            return (Vector::ZERO, Vector::ZERO);
        };
        if !rb.is_dynamic() {
            return (rb.linvel(), rb.angvel());
        }
        let inv_m = rb.mass_properties().effective_inv_mass;
        let inv_i = rb.mass_properties().effective_world_inv_inertia;
        let v = rb.linvel() + (self.gravity + rb.user_force() * inv_m) * self.dt;
        let w = rb.angvel() + (inv_i * rb.user_torque()) * self.dt;
        (v, w)
    }

    /// 绕质心按线性与角速度积分一步后的位姿，用于纯旋转撞墙保底。
    fn integrate_pose(&self, pose: Pose, com: Vector, v: Vector, w: Vector) -> Pose {
        let dq = if w.length_squared() > 1e-10 {
            Rotation::from_scaled_axis(w * self.dt)
        } else {
            Rotation::IDENTITY
        };
        Pose::from_parts(
            com + v * self.dt + dq * (pose.translation - com),
            (dq * pose.rotation).normalize(),
        )
    }
}

impl PhysicsHooks for GrazingContactHook {
    fn modify_solver_contacts(&self, ctx: &mut ContactModificationContext) {
        let ModifiableContacts::Rigid(ref mut rigid) = ctx.contacts else {
            return;
        };
        if rigid.solver_contacts.is_empty() {
            return;
        }
        let (Some(co1), Some(co2)) = (
            ctx.colliders.get(ctx.collider1),
            ctx.colliders.get(ctx.collider2),
        ) else {
            return;
        };
        let (pos1, pos2) = (*co1.position(), *co2.position());
        let (inv1, inv2) = (pos1.inverse(), pos2.inverse());
        let local_n1 = (inv1.rotation * *rigid.normal).normalize_or_zero();
        let local_n2 = (inv2.rotation * (-*rigid.normal)).normalize_or_zero();
        let is_face_n1 = is_face_aligned(local_n1);
        let is_face_n2 = is_face_aligned(local_n2);
        // 仅当法线对齐方块面时才按深度走快速通道；非面法线（棱/角）须经缩盒 SAT
        // 校验，避免 `120 Hz` 细步下共面擦缝在首步产生欧氏角距 `< -PENETRATION_KEEP` 的幽灵卡滞。
        if (is_face_n1 || is_face_n2)
            && rigid
                .solver_contacts
                .iter()
                .all(|sc| sc.dist < -PENETRATION_KEEP)
        {
            return;
        }
        let rb1 = ctx.rigid_body1.and_then(|h| ctx.bodies.get(h));
        let rb2 = ctx.rigid_body2.and_then(|h| ctx.bodies.get(h));

        let (pos12, pos21) = (inv1 * pos2, inv2 * pos1);
        let (v1_lin, w1) = self.predicted_vels(rb1);
        let (v2_lin, w2) = self.predicted_vels(rb2);
        let com1 = rb1.map_or(Vector::ZERO, RigidBody::center_of_mass);
        let com2 = rb2.map_or(Vector::ZERO, RigidBody::center_of_mass);
        let pos12_end = (w1.length_squared() > 1e-6 || w2.length_squared() > 1e-6).then(|| {
            let p1 = self.integrate_pose(pos1, com1, v1_lin, w1);
            let p2 = self.integrate_pose(pos2, com2, v2_lin, w2);
            p1.inverse() * p2
        });

        let mut all_speculative = !is_face_n1 && !is_face_n2;
        let mut shared_entry: Option<Vector> = None;
        let mut entry_consistent = true;
        let (mut boxes1, mut boxes2, mut scratch) = (Vec::new(), Vec::new(), Vec::new());

        rigid.solver_contacts.retain(|sc| {
            if sc.dist < -PENETRATION_KEEP && (is_face_n1 || is_face_n2) {
                all_speculative = false;
                return true;
            }
            local_boxes_near(co2, inv2 * sc.anchor2, &mut boxes2);
            if boxes2.is_empty() {
                all_speculative = false;
                return true;
            }
            let push = sc.dist.max(0.0) + 2.0 * GRAZE_EPS;
            if is_face_n1 && face_overlaps(co1, &boxes2, pos12, -local_n1 * push, &mut boxes1) {
                return true;
            }
            if is_face_n2 {
                local_boxes_near(co1, inv1 * sc.anchor1, &mut boxes1);
                if face_overlaps(co2, &boxes1, pos21, -local_n2 * push, &mut scratch) {
                    return true;
                }
            }

            let v1 = v1_lin + w1.cross(sc.anchor1 - com1);
            let v2 = v2_lin + w2.cross(sc.anchor2 - com2);
            let disp_raw = inv1.rotation * ((v2 - v1) * self.dt);
            let disp_len = disp_raw.length();
            let disp1 = if disp_len > 1e-5 {
                disp_raw * ((disp_len + PREDICTION_PAD) / disp_len)
            } else {
                disp_raw
            };

            let (mut best_hit, mut end_hit) = (None::<(f32, Vector)>, false);
            for &(lo2, hi2) in &boxes2 {
                let Some(aabb) = swept_shrunk_aabb(lo2, hi2, pos12, disp1, pos12_end) else {
                    continue;
                };
                boxes_in_aabb(co1, aabb, &mut boxes1);
                for &(lo1, hi1) in &boxes1 {
                    if let Some(hit) = swept_obb_overlaps_aabb(lo1, hi1, lo2, hi2, pos12, disp1) {
                        if best_hit.is_none_or(|(bt, _)| hit.0 < bt) {
                            best_hit = Some(hit);
                        }
                    } else if pos12_end.is_some_and(|p_end| {
                        swept_obb_overlaps_aabb(lo1, hi1, lo2, hi2, p_end, Vector::ZERO).is_some()
                    }) {
                        end_hit = true;
                    }
                }
            }
            let keep = best_hit.is_some() || end_hit;
            if keep && all_speculative {
                update_entry(
                    sc.dist,
                    best_hit,
                    pos1.rotation,
                    &mut all_speculative,
                    &mut shared_entry,
                    &mut entry_consistent,
                );
            }
            keep
        });

        // 仅当原法线为斜向棱角法线、全部留存点为非零距离推测接触且扫掠入面法线一致时对齐。
        if all_speculative && entry_consistent && !rigid.solver_contacts.is_empty() {
            if let Some(entry_n) = shared_entry.filter(|n| n.length_squared() > 0.5) {
                if rigid.normal.dot(entry_n) < NORMAL_ALIGN_COS
                    && rigid
                        .solver_contacts
                        .iter()
                        .all(|sc| (sc.anchor2 - sc.anchor1).dot(entry_n) >= 0.0)
                {
                    *rigid.normal = entry_n;
                    for sc in rigid.solver_contacts.iter_mut() {
                        sc.dist = (sc.anchor2 - sc.anchor1).dot(entry_n);
                    }
                }
            }
        }
    }
}

fn update_entry(
    dist: f32,
    best_hit: Option<(f32, Vector)>,
    rot1: Rotation,
    all_spec: &mut bool,
    shared: &mut Option<Vector>,
    consistent: &mut bool,
) {
    if dist <= 0.0 {
        *all_spec = false;
    } else if let Some((_, axis)) = best_hit.filter(|(t, a)| *t > 0.0 && a.length_squared() > 0.5) {
        let wn = (rot1 * axis).normalize_or_zero();
        match *shared {
            None => *shared = Some(wn),
            Some(prev) if prev.dot(wn) < 0.99 => *consistent = false,
            Some(_) => {}
        }
    } else {
        *consistent = false;
    }
}
