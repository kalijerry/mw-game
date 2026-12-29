//! 只凭服务器落点和船体状态变化发出受击反馈。不改方块，也不把旧伤当成新命中。

use super::{damage::History, Effect, Guns, Kind};
use crate::spaces::{fleet::Yard, ArmorFxCue, ArmorFxKind};
use glam::{DVec3, Vec3};
use mw_gun_deck::{GunFrame, Strike};
use mw_space_store::SpaceKey;
use std::collections::BTreeMap;

// 命中与船体通过不同快照送达，短时跟踪命中点，让漏水口随船移动。
#[derive(Clone, Copy, Debug)]
pub(super) struct Anchor {
    space: SpaceKey,
    local: [f64; 3],
    inward: [f64; 3],
}

impl Effect {
    pub(super) fn track(&mut self, yard: Option<&Yard>) -> bool {
        let Some(a) = self.anchor else { return true };
        let Some(pose) = yard.and_then(|y| y.fleet.shown(a.space)) else {
            return false;
        };
        let inward = DVec3::from(pose.way_out(a.inward));
        self.at = pose.point_out(a.local).into();
        if self.kind == Kind::Leak {
            self.at += inward * 0.85;
            self.dir = inward.as_vec3();
        } else {
            self.dir = (-inward).as_vec3();
        }
        true
    }
}

struct Contact {
    anchor: Anchor,
    age: f32,
}

#[derive(Default)]
pub(super) struct Impacts {
    clock: f64,
    baseline: BTreeMap<SpaceKey, History>,
    pending: Vec<Contact>,
    wait: f32,
}

impl Guns {
    pub(super) fn strike(&mut self, hit: Strike, frame: &GunFrame, yard: Option<&Yard>) {
        let at = DVec3::from(hit.at);
        if hit.kind == 0 {
            self.emit(Effect::new(Kind::Splash, at, Vec3::Y, 1.));
            return;
        }
        let path = self
            .frame
            .shells
            .iter()
            .find(|s| s.id == hit.id)
            .map(|s| DVec3::from(s.velocity))
            .or_else(|| {
                frame
                    .events
                    .iter()
                    .find(|s| s.id == hit.id && s.kind == 0)
                    .map(|s| at - DVec3::from(s.at))
            })
            .or_else(|| self.origins.get(&hit.id).map(|&origin| at - origin));
        let outward = -path.and_then(DVec3::try_normalize).unwrap_or(-DVec3::Y);
        self.emit(Effect::new(Kind::Hit, at, outward.as_vec3(), 1.));
        if hit.kind != 2 {
            return;
        }
        let key = SpaceKey(hit.space);
        let Some(yard) = yard else { return };
        let Some(pose) = yard.fleet.shown(key) else {
            return;
        };
        let impacts = &mut self.impacts;
        if impacts.pending.len() >= 32 {
            impacts.pending.remove(0);
        }
        impacts.pending.push(Contact {
            anchor: Anchor {
                space: key,
                local: pose.point_in(hit.at),
                inward: pose.way_in((-outward).to_array()),
            },
            age: 0.,
        });
    }

    pub(super) fn update_impacts(&mut self, dt: f32, yard: Option<&Yard>) {
        let Some(yard) = yard else { return };
        let impacts = &mut self.impacts;
        impacts.clock += f64::from(dt);
        let clock = impacts.clock;
        impacts.wait -= dt;
        if impacts.wait <= 0. {
            // 装填后才定期采样，不取船体格表，也不逐帧重建装甲视图。
            impacts.wait = 0.35;
            if self.frame.turrets.iter().any(|g| g.breech != 0) || !self.frame.shells.is_empty() {
                impacts
                    .baseline
                    .retain(|k, _| yard.fleet.pose(*k).is_some());
                for key in yard.fleet.keys() {
                    impacts
                        .baseline
                        .entry(key)
                        .or_default()
                        .sample(yard, key, clock);
                }
            } else if impacts.pending.is_empty() && self.effects.is_empty() {
                impacts.baseline.clear();
            }
        }
        let mut born = Vec::new();
        let baseline = &mut impacts.baseline;
        // 倒序匹配。凹陷按格分配，只有整船汇总的断缝和进水优先配给最近一弹。
        for p in impacts.pending.iter_mut().rev() {
            p.age += dt;
            let Some(pose) = yard.fleet.shown(p.anchor.space) else {
                p.age = 3.;
                continue;
            };
            let at = DVec3::from(pose.point_out(p.anchor.local));
            let inward = DVec3::from(pose.way_out(p.anchor.inward));
            let history = baseline.entry(p.anchor.space).or_default();
            history.sample(yard, p.anchor.space, clock);
            let first = born.len();
            let mut armor = |kind, intensity| {
                let cue = ArmorFxCue {
                    space: p.anchor.space,
                    at,
                    normal: (-inward).as_vec3(),
                    kind,
                    intensity,
                };
                born.push(Effect::from(cue));
            };
            if history.take_dent(p.anchor.local.into(), clock) {
                armor(ArmorFxKind::Spark, 1.);
                armor(ArmorFxKind::Smoke, 0.8);
            }
            if history.take_seam(clock) {
                armor(ArmorFxKind::SeamBurst, 1.);
            }
            if history.take_water(clock) {
                born.push(Effect::new(
                    Kind::Leak,
                    at + inward * 0.85,
                    inward.as_vec3(),
                    1.,
                ));
            }
            for effect in &mut born[first..] {
                if matches!(effect.kind, Kind::Leak | Kind::Seam) {
                    effect.anchor = Some(p.anchor);
                }
            }
        }
        impacts.pending.retain(|p| p.age < 3.);
        for e in born {
            self.emit(e);
        }
    }
}

impl From<ArmorFxCue> for Effect {
    fn from(cue: ArmorFxCue) -> Self {
        let kind = match cue.kind {
            ArmorFxKind::Spark => Kind::Spark,
            ArmorFxKind::Smoke => Kind::Smoke,
            ArmorFxKind::SeamBurst => Kind::Seam,
        };
        Self::new(kind, cue.at, cue.normal, cue.intensity)
    }
}
