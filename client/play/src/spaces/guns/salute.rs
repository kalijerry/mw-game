//! 从两次权威快照配对出膛与弹道。空膛也可能是退弹，单凭炮位输入不点火。

use super::{Effect, Guns, Kind};
use crate::spaces::fleet::Yard;
use glam::DVec3;
use mw_gun_deck::{GunFrame, GunState};
use mw_space_store::SpaceKey;
use mw_world::Coord;
use std::collections::BTreeMap;

type Ring = (u32, [Coord; 3]);

fn ring(g: &GunState) -> Ring {
    (g.space, g.ring)
}

struct Launch {
    at: DVec3,
    dir: DVec3,
    heavy: bool,
}

impl Launch {
    fn distance(&self, at: DVec3, heavy: Option<bool>) -> Option<f64> {
        if heavy.is_some_and(|h| h != self.heavy) {
            return None;
        }
        let ray = at - self.at;
        let along = ray.dot(self.dir);
        let across = (ray - along * self.dir).length_squared();
        // 两帧之间船会移动、炮弹会下坠；近距离优先找同一根炮管。
        (along >= -1. && across <= (1.5 + 0.05 * along).powi(2))
            .then_some(across + along.abs() * 0.01)
    }
}

impl Guns {
    pub(super) fn salute(&mut self, frame: &GunFrame, yard: Option<&Yard>) {
        let Some(yard) = yard else { return };
        if self.frame.turrets.is_empty() || (frame.shells.is_empty() && frame.events.is_empty()) {
            return;
        }
        let loaded: BTreeMap<_, _> = self
            .frame
            .turrets
            .iter()
            .filter(|g| g.breech != 0 && g.left == 0)
            .map(|g| (ring(g), g.heavy))
            .collect();
        if loaded.is_empty() {
            return;
        }
        let mut launches: Vec<_> = frame
            .turrets
            .iter()
            .filter_map(|gun| {
                if gun.breech != 0 || loaded.get(&ring(gun)) != Some(&gun.heavy) {
                    return None;
                }
                let pose = yard.fleet.shown(SpaceKey(gun.space))?;
                let flight = gun.launch(pose)?;
                Some(Launch {
                    at: flight.at.from_origin([0.; 3]).into(),
                    dir: DVec3::from(flight.velocity).try_normalize()?,
                    heavy: gun.heavy,
                })
            })
            .collect();
        if launches.is_empty() {
            return;
        }
        // 近射可能在两帧之间就已经命中，只有落点而没有在飞弹。
        let mut ids = std::collections::BTreeSet::new();
        ids.extend(self.frame.shells.iter().map(|s| s.id));
        ids.extend(self.seen.iter().map(|&(_, id, _)| id));
        let shots = frame.shells.iter().map(|s| (s.id, s.at, Some(s.heavy)));
        let previous_step = self.frame.step;
        let ends = frame
            .events
            .iter()
            .filter(|s| s.step >= previous_step)
            .map(|s| (s.id, s.at, None));
        for (id, at, heavy) in shots.chain(ends) {
            if launches.is_empty() {
                break;
            }
            if !ids.insert(id) {
                continue;
            }
            let candidates = launches
                .iter()
                .enumerate()
                .filter_map(|(i, l)| Some((i, l.distance(at.into(), heavy)?)));
            if let Some((i, _)) = candidates.min_by(|a, b| a.1.total_cmp(&b.1)) {
                let launch = launches.swap_remove(i);
                self.origins.insert(id, launch.at);
                self.emit(Effect::new(
                    Kind::Muzzle,
                    launch.at,
                    launch.dir.as_vec3(),
                    if launch.heavy { 1. } else { 0.68 },
                ));
            }
        }
    }
}
