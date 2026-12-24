//! 从 `vehicles` 拆出：`ride`、`ridden_pose`、`take_vehicle`。

use super::*;

impl VoxelGame {
    /// 每帧一次，在玩家移动之前：推进所有活跃的载具，乘坐时把移动输入交给它。
    pub(crate) fn ride(&mut self, mut input: FrameInput, dt: f32) -> FrameInput {
        // 被传送、重生或换维度挪走的人不再算在车上；死了也下车。
        if let Some(id) = self.vehicles.riding {
            let away = !self.on_deck(id)
                && self
                    .motion(id)
                    .is_none_or(|m| m.pos().distance(self.player.body.pos) > 2.0);
            if away || self.life.dom.rec().is_dead() {
                self.vehicles.riding = None;
                self.player.set_seat(None);
            }
        }
        self.vehicles.unseen = self.vehicles.unseen.map(|t| t + dt);
        let sneak = input.movement.sneak;
        if self.vehicles.riding.is_some() && sneak && !self.vehicles.sneak_down {
            self.dismount();
            input.movement.sneak = false;
        }
        self.vehicles.sneak_down = sneak;
        let back = input.movement.forward < 0.0;
        let flip = back && !self.vehicles.back_down;
        self.vehicles.back_down = back;

        self.vehicles.parked = self.vehicles.parked.take().and_then(|p| p.wait(dt));
        if self
            .vehicles
            .riding
            .is_some_and(|id| self.sync_deck_ride(id, &mut input, dt))
        {
            return input;
        }
        // 联机时别人的载具由服务端推送，本机只推进自己坐的那辆。
        let ids: Vec<u64> = match self.remote_life {
            Some(_) => self.vehicles.riding.into_iter().collect(),
            None => self
                .dim
                .actors
                .active_iter()
                .filter(|r| !self.dim.actors.crew.holds(r.id))
                .filter(|r| {
                    self.dim
                        .actors
                        .kind_name(r.kind)
                        .is_some_and(|k| item_of(k).is_some())
                })
                .map(|r| r.id)
                .collect(),
        };
        self.vehicles.motions.retain(|id, _| ids.contains(id));
        for id in ids {
            let Some(mut m) = self.motion(id) else {
                continue;
            };
            let driven = self.vehicles.riding == Some(id);
            let before = m;
            advance(self, &mut m, driven.then_some(&input), driven && flip, dt);
            self.vehicles.motions.insert(id, m);
            if pose(&m) != pose(&before) {
                self.dim.actors.set_actor_pose(id, pose(&m));
            }
            if driven {
                if dt > 0.0 {
                    self.vehicles.carried = ((m.pos() - before.pos()).as_vec3() / dt).with_y(0.0);
                }
                self.player.set_seat(Some((m.seat(), SEAT_EYE)));
                input.movement = Default::default();
                input.sprint_pressed = false;
            }
        }
        input
    }

    /// 自己坐着的那辆画在哪：编号、位置和朝向。
    pub(crate) fn ridden_pose(&self) -> Option<(u64, [f64; 3], f32)> {
        let id = self.vehicles.riding?;
        let m = self.vehicles.motions.get(&id)?;
        Some((id, m.pos().to_array(), flip_yaw(m.yaw())))
    }
}
