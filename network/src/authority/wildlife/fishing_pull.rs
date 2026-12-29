//! 钓鱼空挥提竿钩拉近处生物的宿主辅助。

use super::Wildlife;
use mw_coord::Coord;
use mw_mod_actors::{ActorsRead, Op as ActorOp};
use mw_sandbox::fishing::MAX_BOBBER_RANGE_MM;

/// 用 `i128` 差值与单轴上限校验两点三维间距不超过 `max_mm`，避免极端 `Coord` 溢出或回绕。
pub(in crate::authority) fn within_range_mm(
    a: [Coord; 3],
    b: [Coord; 3],
    max_mm: i64,
) -> Option<i128> {
    if max_mm < 0 {
        return None;
    }
    let max_i = i128::from(max_mm);
    let max_r2 = max_i.saturating_mul(max_i);
    let mut d2: i128 = 0;
    for (&pa, &pb) in a.iter().zip(&b) {
        let d = i128::from(pa) - i128::from(pb);
        if d.abs() > max_i {
            return None;
        }
        d2 = d2.saturating_add(d.saturating_mul(d));
    }
    (d2 <= max_r2).then_some(d2)
}

impl Wildlife {
    fn is_hookable_actor(&self, id: u64, name: Option<&str>) -> bool {
        if self.ridden(id) {
            return false;
        }
        let Some(name) = name else {
            return false;
        };
        if mw_transport::item_of(name).is_some() {
            return false;
        }
        !matches!(
            name,
            mw_crew::DRONE_KIND
                | mw_crew::TRUCK_KIND
                | mw_mainline::ENTITY_RIFT_SENTINEL
                | mw_mainline::ENTITY_SANCTUM_WARDEN
        )
    }

    /// 把距 `bobber_mm` 不超过 `radius_mm` 的最近一只可钩拉生物朝 `target_mm` 赋牵引速度。
    /// 仅修改速度、不直接瞬移 `pos_mm`，避免将生物拉入或拉穿实心方块。
    pub(in crate::authority) fn pull_actor_near(
        &mut self,
        bobber_mm: [Coord; 3],
        target_mm: [Coord; 3],
        radius_mm: i64,
    ) -> bool {
        if within_range_mm(bobber_mm, target_mm, MAX_BOBBER_RANGE_MM).is_none() {
            return false;
        }
        let mut best: Option<(i128, u64, mw_runtime::ActorPose)> = None;
        for rec in self.actors.book().active() {
            if !self.is_hookable_actor(rec.id, self.actors.names().name(rec.kind)) {
                continue;
            }
            let Some(d2) = within_range_mm(rec.pose.pos_mm, bobber_mm, radius_mm) else {
                continue;
            };
            if best.as_ref().is_none_or(|(bd, ..)| d2 < *bd) {
                best = Some((d2, rec.id, rec.pose));
            }
        }
        let Some((_, id, mut pose)) = best else {
            return false;
        };
        let dx = (i128::from(target_mm[0]) - i128::from(pose.pos_mm[0])) as f64;
        let dz = (i128::from(target_mm[2]) - i128::from(pose.pos_mm[2])) as f64;
        let horiz = (dx * dx + dz * dz).sqrt();
        pose.vel_mm_s = if horiz < 1.0 {
            [0, 2_400, 0]
        } else {
            let speed = (horiz * 1.2).clamp(2_000.0, 4_500.0);
            [
                (dx / horiz * speed).round() as i32,
                2_400,
                (dz / horiz * speed).round() as i32,
            ]
        };
        !self.run_actor_op(ActorOp::SetPose { id, pose }).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Wildlife, WANDERER};
    use super::within_range_mm;
    use mw_mod_actors::ActorsRead;
    use mw_runtime::{MemoryStore, Residency};
    use mw_sandbox::fishing::{HOOK_RADIUS_MM, MAX_BOBBER_RANGE_MM};
    use std::collections::BTreeSet;

    fn fresh_wildlife() -> Wildlife {
        let mut store = MemoryStore::default();
        Wildlife::open(&mut store, 7, 0, &BTreeSet::new(), Default::default()).unwrap()
    }

    #[test]
    fn pull_actor_near_guards_extreme_coords_and_range_without_teleport() {
        let mut w = fresh_wildlife();
        let base = i64::MAX - 10_000;
        let id = w
            .spawn_with(WANDERER, [base, 64_000, base], Residency::Persistent)
            .unwrap();
        let before = w.actors.book().active().find(|r| r.id == id).unwrap().pose;

        // 极端坐标下不 panic/回绕，只赋牵引速度且不瞬移 pos_mm。
        let bobber = [base + 1_000, 64_000, base];
        let target = [base + 6_000, 64_000, base];
        assert!(w.pull_actor_near(bobber, target, HOOK_RADIUS_MM));
        let after = w.actors.book().active().find(|r| r.id == id).unwrap().pose;
        assert_eq!(after.pos_mm, before.pos_mm);
        assert!(after.vel_mm_s[0] > 0);
        assert_eq!(after.vel_mm_s[1], 2_400);

        // 超出浮漂最大距离或跨 i64 极值时拒绝钩拉。
        assert!(within_range_mm([i64::MIN, 0, 0], [i64::MAX, 0, 0], MAX_BOBBER_RANGE_MM).is_none());
        let far = [base - MAX_BOBBER_RANGE_MM - 5_000, 64_000, base];
        assert!(!w.pull_actor_near(bobber, far, HOOK_RADIUS_MM));
    }

    #[test]
    fn pull_actor_near_skips_vehicles_drones_bosses_and_ridden_actors() {
        let mut w = fresh_wildlife();
        let pos = [10_000, 64_000, 10_000];
        let bobber = [10_500, 64_000, 10_000];
        let target = [15_000, 64_000, 10_000];
        for kind in [
            mw_transport::BOAT_KIND,
            mw_transport::CART_KIND,
            mw_transport::MOUNT_KIND,
            mw_crew::DRONE_KIND,
            mw_crew::TRUCK_KIND,
            mw_mainline::ENTITY_RIFT_SENTINEL,
            mw_mainline::ENTITY_SANCTUM_WARDEN,
        ] {
            w.spawn_with(kind, pos, Residency::Persistent).unwrap();
        }
        assert!(!w.pull_actor_near(bobber, target, HOOK_RADIUS_MM));

        // 正在被骑乘的普通生物同样跳过；未骑乘时仅赋速度拉动。
        let actor = w.spawn_with(WANDERER, pos, Residency::Persistent).unwrap();
        w.set_rider(1, Some(actor));
        assert!(!w.pull_actor_near(bobber, target, HOOK_RADIUS_MM));
        w.set_rider(1, None);
        assert!(w.pull_actor_near(bobber, target, HOOK_RADIUS_MM));
        let after = w
            .actors
            .book()
            .active()
            .find(|r| r.id == actor)
            .unwrap()
            .pose;
        assert_eq!(after.pos_mm, pos);
        assert!(after.vel_mm_s[0] > 0);
    }
}
