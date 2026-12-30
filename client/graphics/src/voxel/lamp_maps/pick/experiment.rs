//! 近灯优先，余下的槽按主视图选灯，并限速交接。
mod screen;

use super::{Casters, ChunkTable, Held, Lamp, Roster, FADE, LAMPS, REACH};
use crate::voxel::lamp_maps::MORE;
use glam::{Mat4, Vec3};
use screen::{Camera, Screen};

const NEAREST: usize = 3;
const CLOSE: f32 = 4.;
const STEP: f32 = 0.25;
const SAMPLE_EVERY: u64 = 8;
const EXPLORE_EVERY: u64 = 96;
/// 视点或灯光不动后，允许几次重投影再停止换图。
const SETTLE: u64 = 3 * SAMPLE_EVERY;

#[derive(Clone, Copy)]
struct Candidate {
    lamp: Lamp,
    part: f32,
}

#[derive(Default)]
pub(super) struct State {
    candidates: Vec<Candidate>,
    selector: Selector,
    version: Option<u64>,
}

impl State {
    pub(super) fn fallback(&self) -> impl Iterator<Item = (Lamp, f32)> + '_ {
        self.candidates.iter().map(|c| (c.lamp, c.part))
    }
}

#[derive(Default)]
struct Selector {
    screen: Screen,
    rng: Random,
    planned: [Option<Lamp>; LAMPS],
    sampled_from: Option<Camera>,
    frame: u64,
    sampled_at: u64,
    input_at: u64,
    explored_at: u64,
}

impl Roster {
    pub(super) fn select_maps(
        &mut self,
        table: &ChunkTable,
        eye: Vec3,
        view: Mat4,
        faces: &[Mat4; 6],
        changed: bool,
    ) {
        let state = self.reservoir.get_or_insert_default();
        let selector = &mut state.selector;
        let candidates = &mut state.candidates;
        let updated = state.version != self.version;
        state.version = self.version;
        let camera = Camera {
            eye,
            projection: view,
        };
        // 只从旧清单可覆盖的灯里选图，清单之外仍只走原来的方块光。
        let mut lamps_changed = false;
        if changed || updated {
            let cut = self.near.get(MORE).map_or(REACH, |(away, _)| *away);
            // 区块网格变了但候选灯相同的情况下，更新投影面即可。
            let old = updated.then(|| candidates.iter().map(|c| c.lamp).collect::<Vec<_>>());
            candidates.clear();
            for &(away, lamp) in self.near.iter().take(MORE) {
                let part = ((cut - away) / FADE).clamp(0., 1.);
                if part > 0. && !candidates.iter().any(|c: &Candidate| c.lamp == lamp) {
                    candidates.push(Candidate { lamp, part });
                }
            }
            lamps_changed =
                old.is_some_and(|old| old.into_iter().ne(candidates.iter().map(|c| c.lamp)));
        }
        let find = |lamp| candidates.iter().position(|c| c.lamp == lamp);
        selector.frame += 1;
        let jumped = selector.sampled_from.is_none_or(|previous| {
            previous.eye.distance_squared(eye) >= 1.
                || previous.forward().dot(camera.forward()) < 0.98
                || previous.projection.w_axis != camera.projection.w_axis
        });
        let moved = selector
            .sampled_from
            .is_some_and(|previous| camera.moved_since(previous));
        let vanished = selector
            .planned
            .iter()
            .flatten()
            .any(|&lamp| find(lamp).is_none());
        if jumped || moved || lamps_changed || vanished {
            selector.input_at = selector.frame;
        }
        if jumped
            || lamps_changed
            || vanished
            || (selector.frame - selector.input_at <= SETTLE
                && selector.frame - selector.sampled_at >= SAMPLE_EVERY)
        {
            selector.select(camera, candidates, moved);
        }

        for slot in 0..LAMPS {
            let Some(old) = self.held[slot].as_ref().map(|h| h.lamp) else {
                continue;
            };
            let kept = selector.planned.contains(&Some(old));
            if let Some(i) = find(old) {
                let held = self.held[slot].as_mut().unwrap();
                held.fade = if kept && held.drawn {
                    held.fade + STEP
                } else {
                    (held.fade - STEP).max(0.)
                }
                .min(candidates[i].part);
                if kept || held.fade > 0. {
                    continue;
                }
            }
            // 原位置和半径的灯换颜色时，沿用已经录好的图层。
            let replacement = selector.planned.iter().flatten().copied().find(|lamp| {
                lamp.at == old.at
                    && lamp.level == old.level
                    && self.held.iter().flatten().all(|h| h.lamp != *lamp)
            });
            if let Some(lamp) = replacement {
                let held = self.held[slot].as_mut().unwrap();
                held.casters.update(table, &lamp, faces);
                held.drawn &= held.casters.dirty == 0;
                held.lamp = lamp;
                held.fade = held.fade.min(candidates[find(lamp).unwrap()].part);
            } else {
                self.held[slot] = None;
            }
        }

        self.order.clear();
        for lamp in selector.planned.iter().flatten().copied() {
            let slot = self
                .held
                .iter()
                .position(|h| h.as_ref().is_some_and(|h| h.lamp == lamp))
                .or_else(|| self.held.iter().position(Option::is_none));
            if let Some(slot) = slot {
                self.held[slot].get_or_insert_with(|| Held {
                    lamp,
                    fade: 0.,
                    drawn: false,
                    casters: Casters::default(),
                });
                self.order.push(slot);
            }
        }
        // 仍在淡出的灯在末尾，也继续走现有的图层更新。
        for (slot, held) in self.held.iter().enumerate() {
            if held.is_some() && !self.order.contains(&slot) {
                self.order.push(slot);
            }
        }
    }
}

impl Selector {
    fn select(&mut self, camera: Camera, candidates: &[Candidate], moved: bool) {
        mw_trace::zone!("draw.scene.lamps.reservoir");
        self.sampled_at = self.frame;
        self.sampled_from = Some(camera);
        let scores = self.screen.scores(camera, candidates, &mut self.rng);
        let mut selected = Vec::with_capacity(LAMPS);
        let distance = |i: usize| camera.eye.distance_squared(candidates[i].lamp.at.into());
        selected.extend((0..candidates.len()).filter(|&i| distance(i) <= CLOSE * CLOSE));
        selected.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)).then_with(|| a.cmp(&b)));
        selected.truncate(LAMPS);
        for i in 0..candidates.len().min(NEAREST) {
            if selected.len() < NEAREST && !selected.contains(&i) {
                selected.push(i);
            }
        }
        let protected = selected.len();
        for &lamp in self.planned.iter().flatten() {
            if selected.len() == LAMPS {
                break;
            }
            if let Some(i) = candidates.iter().position(|c| c.lamp == lamp) {
                if !selected.contains(&i) {
                    selected.push(i);
                }
            }
        }
        let best = |selected: &[usize]| {
            (0..candidates.len())
                .filter(|i| !selected.contains(i))
                .max_by(|&a, &b| scores[a].total_cmp(&scores[b]).then_with(|| b.cmp(&a)))
        };
        while selected.len() < LAMPS {
            let Some(i) = best(&selected) else { break };
            selected.push(i);
        }

        // 急转时同时淡出已经没有贡献的灯。实际重画仍受每帧预算限制。
        for place in protected..selected.len() {
            if scores[selected[place]] == 0. {
                if let Some(i) = best(&selected).filter(|&i| scores[i] > 0.) {
                    selected[place] = i;
                }
            }
        }
        let weakest = (protected..selected.len())
            .min_by(|&a, &b| scores[selected[a]].total_cmp(&scores[selected[b]]));
        if let Some(place) = weakest {
            let explore = moved && self.frame - self.explored_at >= EXPLORE_EVERY;
            if explore {
                self.explored_at = self.frame;
            }
            let minimum = 1.1 * scores[selected[place]];
            let trial = explore
                .then(|| self.explore(&scores, &selected, minimum))
                .flatten();
            if let Some(i) = trial
                .or_else(|| best(&selected).filter(|&i| scores[i] > 1.4 * scores[selected[place]]))
            {
                selected[place] = i;
            }
        }
        self.planned = std::array::from_fn(|i| selected.get(i).map(|&j| candidates[j].lamp));
    }

    fn explore(&mut self, scores: &[f32; MORE], selected: &[usize], minimum: f32) -> Option<usize> {
        let mut mass = 0.;
        let mut pick = None;
        for (i, &score) in scores.iter().enumerate() {
            if score <= minimum || selected.contains(&i) {
                continue;
            }
            mass += score;
            if self.rng.unit() * mass < score {
                pick = Some(i);
            }
        }
        pick
    }
}

struct Random(u32);

impl Default for Random {
    fn default() -> Self {
        Self(0x6a09_e667)
    }
}

impl Random {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.
    }
}

#[cfg(test)]
mod tests;
