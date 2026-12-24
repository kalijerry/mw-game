//! 从 `mirror` 拆出：`drive`、`helm`、`hear` 等。

use super::*;

impl Playback {
    /// 每帧一次，在 [`Playback::show`] 之前：自己开的那辆在本机走 `dt` 秒。
    ///
    /// `seat` 是坐在哪辆上、按着什么；没在开时为 `None`，刚下来的那辆会接着算到停稳。
    pub fn drive<W: BlockAccess + ?Sized>(
        &mut self,
        scene: &Scene<'_, W>,
        seat: Option<(SpaceKey, Controls)>,
        dt: f32,
    ) {
        if let Some((key, _)) = seat {
            if self.lead.as_ref().is_none_or(|l| l.key != key) && self.tracks.contains_key(&key) {
                let step = step_at(self.latest);
                let env = scene.fleet.physics.env();
                self.lead = Some(Lead::new(key, scene.fleet.physics.tune, step, env));
            }
        }
        self.lead.take_if(|l| seat.is_none() && l.over());
        let Some(lead) = &mut self.lead else { return };
        lead.hold(seat.map(|(_, c)| c));
        let each = self.tracks.iter().filter_map(|(&key, t)| {
            let &(at, pose) = t.samples.back()?;
            let (revision, step) = (t.revision, step_at(at));
            Some(Fix {
                key,
                revision,
                step,
                pose,
            })
        });
        let fixes: Vec<Fix> = each.collect();
        let shift = lead.advance(scene, &fixes, f64::from(dt.max(0.0)));
        if let (Some((was, is)), Some(t)) = (shift, self.tracks.get_mut(&lead.key)) {
            t.slip.absorb(&was, &is);
        }
    }

    /// 该报给服务端的按键；没在开时没有。
    #[must_use]
    pub fn helm(&self) -> Option<HelmAsk> {
        self.lead.as_ref()?.ask()
    }

    /// 服务端对按键的回答。
    pub fn hear(&mut self, tell: &HelmTell) {
        if let Some(lead) = self.lead.as_mut().filter(|l| l.key.0 == tell.key) {
            lead.hear(tell);
        }
    }

    /// 世界的一格变了，或它所在的区块刚到。
    pub fn ground_changed(&mut self, at: BlockPos) {
        if let Some(lead) = &mut self.lead {
            lead.ground_changed(at);
        }
    }

    /// 画面往前走 `dt` 秒，摆好每一辆。
    pub fn show(&mut self, fleet: &mut Fleet, dt: f32) {
        let lag = (self.gap * 1.5 + 20.0).clamp(LEAST_LAG, MOST_LAG);
        let target = self.latest - lag;
        let dt = f64::from(dt.max(0.0));
        let clock = match self.clock {
            Some(c) if (target - c).abs() < JUMP => {
                let c = c + dt * 1000.0;
                // 一点点往应该在的时刻靠，看不出快慢变化。
                c + (target - c) * (dt * 2.0).min(1.0)
            }
            _ => target,
        };
        self.clock = (!self.tracks.is_empty()).then_some(clock);
        fleet.blend = 1.0;
        let radius = f64::from(fleet.wheel_radius());
        for (key, track) in &mut self.tracks {
            while track.samples.len() > 2 && track.samples[1].0 <= clock {
                track.samples.pop_front();
            }
            let led = self.lead.as_ref().filter(|l| l.key == *key);
            let led = led.and_then(Lead::view);
            let Some(real) = led.or_else(|| at(&track.samples, clock)) else {
                continue;
            };
            if let Some((_, was)) = track.last.filter(|(l, _)| *l != led.is_some()) {
                track.slip.absorb(&was, &real);
            }
            track.last = Some((led.is_some(), real));
            track.slip.fade(dt);
            let pose = track.slip.show(&real);
            let Some(b) = fleet.berths.get_mut(key) else {
                continue;
            };
            b.before = pose;
            if let State::Mirrored(now, spin) = &mut b.state {
                *now = pose;
                let [x, _, z] = b.heading.back_way([0.0, 0.0, -1.0]);
                let way = pose.way_out([x, 0.0, z]);
                let speed: f64 = (0..3).map(|i| way[i] * pose.velocity[i]).sum();
                let turned = f64::from(spin.roll) + speed * dt / radius;
                spin.roll = (turned % std::f64::consts::TAU) as f32;
                let lock = spin.controls.steer * LOCK / (1.0 + speed.abs() as f32 * 0.07);
                let most = 3.0 * dt as f32;
                spin.steer += (lock - spin.steer).clamp(-most, most);
            }
        }
    }
}
