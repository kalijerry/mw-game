//! 从 `passengers` 拆出：`walkers`、`on_deck`、`refuse_on_deck` 等。

use super::*;

impl VoxelGame {
    /// 这只由会动的甲板带着走。
    pub(crate) fn on_deck(&self, id: u64) -> bool {
        self.dim.actors.crew.holds(id) || self.dim.spaces.riders.0.contains_key(&id)
    }

    /// 在会动的甲板上：坐骑和船可以骑，矿车等仍拒绝并提示原因。
    pub(crate) fn refuse_on_deck(&mut self, id: u64) -> bool {
        let held = self.on_deck(id);
        let rideable = self
            .actor_record(id)
            .and_then(|r| self.dim.actors.kind_name(r.kind))
            .is_some_and(rideable_on_deck);
        let refuse = held && !rideable;
        if refuse {
            let why = crate::i18n::tr("play.vehicle.on_deck");
            self.life.pending_notices.push(why);
        }
        refuse
    }

    /// 甲板上的生物按画面里的车身重新摆，跟着一起歪。
    pub(crate) fn stand_on_decks(&self, all: &mut [ActorRenderInstance]) {
        let actors = &self.dim.actors;
        let told = &self.dim.spaces.riders.0;
        if actors.crew.is_empty() && told.is_empty() {
            return;
        }
        let remote = self.remote_life.is_some();
        let now_ms = if remote {
            self.remote_space_ms()
        } else {
            self.dim.simulation.now_ms()
        };
        for a in all {
            let place = if remote {
                told.get(&a.id).map(|s| (s.space, s.at.to_array(), s.yaw))
            } else {
                let mine = actors.crew.aboard(a.id);
                mine.map(|(key, at, yaw)| (key, at, (f64::from(yaw) / 1_000.0).to_radians()))
            };
            let Some((key, at, yaw)) = place else {
                continue;
            };
            let Some(deck) = self.dim.spaces.seen(key, now_ms) else {
                continue;
            };
            a.pos = deck.point_out(at);
            let turn = DQuat::from_array(deck.turn_at(at).0).normalize();
            let own = DQuat::from_rotation_y(yaw);
            let (yaw, lean, roll) = (turn * own).to_euler(EulerRot::YXZ);
            a.yaw = yaw.rem_euclid(std::f64::consts::TAU) as f32;
            a.tilt = [lean as f32, roll as f32];
        }
    }
}
