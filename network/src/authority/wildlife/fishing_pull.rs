//! 钓鱼空挥提竿钩拉近处生物的宿主辅助。

use super::Wildlife;
use mw_coord::Coord;
use mw_mod_actors::{ActorsRead, Op as ActorOp};

impl Wildlife {
    /// 把距 `bobber_mm` 不超过 `radius_mm` 的最近一只生物朝 `target_mm` 拉动。
    pub(in crate::authority) fn pull_actor_near(
        &mut self,
        bobber_mm: [Coord; 3],
        target_mm: [Coord; 3],
        radius_mm: i64,
    ) -> bool {
        let r2 = (radius_mm as i128).saturating_mul(radius_mm as i128);
        let mut best: Option<(i128, u64, mw_runtime::ActorPose)> = None;
        for rec in self.actors.book().active() {
            let mut d2: i128 = 0;
            let mut within = true;
            for (&p, &b) in rec.pose.pos_mm.iter().zip(&bobber_mm) {
                let d = i128::from(p) - i128::from(b);
                if d.abs() > i128::from(radius_mm) {
                    within = false;
                    break;
                }
                d2 = d2.saturating_add(d.saturating_mul(d));
            }
            if within && d2 <= r2 && best.as_ref().is_none_or(|(bd, ..)| d2 < *bd) {
                best = Some((d2, rec.id, rec.pose));
            }
        }
        let Some((_, id, mut pose)) = best else {
            return false;
        };
        let dx = (target_mm[0] - pose.pos_mm[0]) as f64;
        let dz = (target_mm[2] - pose.pos_mm[2]) as f64;
        let horiz = (dx * dx + dz * dz).sqrt().max(1.0);
        // 拉动一小段并赋予向上回弹速度，既可见位移又避免穿墙。
        let step_mm = horiz.min(2_400.0);
        pose.pos_mm[0] = pose.pos_mm[0].saturating_add((dx / horiz * step_mm).round() as Coord);
        pose.pos_mm[2] = pose.pos_mm[2].saturating_add((dz / horiz * step_mm).round() as Coord);
        pose.vel_mm_s = [
            (dx / horiz * 3_500.0).round() as i32,
            2_400,
            (dz / horiz * 3_500.0).round() as i32,
        ];
        !self.run_actor_op(ActorOp::SetPose { id, pose }).is_empty()
    }
}
