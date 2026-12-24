//! 从 `passengers` 拆出：`walkers`、`on_deck`、`refuse_on_deck` 等。

use super::*;

impl VoxelGame {
    /// 在册的，以及进了某个空间范围的。
    pub(super) fn walkers(&self, decks: &[Deck<'_>]) -> Vec<Walker> {
        let actors = &self.dim.actors;
        let sim = self.sim_range();
        let riding = self.riding();
        let near = |r: &&ActorRecord| {
            let c = r.pose.chunk();
            let at = r.pose.pos_mm.map(|v| (v as f64) / 1_000.0);
            let keep_riding =
                Some(r.id) != riding || actors.kind_name(r.kind).is_some_and(rideable_on_deck);
            keep_riding
                && sim.contains(mw_world::ChunkPos::new(c.x, c.y, c.z))
                && (actors.crew.holds(r.id) || decks.iter().any(|d| d.covers(at)))
        };
        let all = actors.active_iter().filter(near);
        all.filter_map(|r| {
            let spec = actors.spec(r.kind)?;
            let kind = actors.kind_name(r.kind)?;
            let at = DVec3::from(r.pose.pos_mm.map(|v| (v as f64) / 1_000.0));
            if kind == CART_KIND && mw_transport::Cart::at(&Rails(self), at, 0.0).is_some() {
                return None;
            }
            let (p, size) = (&r.pose, [spec.half_width_mm, spec.height_mm]);
            let place = Place::from_mm(p.pos_mm, p.vel_mm_s, p.yaw_mdeg);
            Walker::of(r.id, kind, size, spec.speed_mm_s, place)
        })
        .collect()
    }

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
