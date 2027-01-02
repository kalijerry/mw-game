//! 只交付当前请求的完整地形，移动期间继续显示上一份。
use super::coord;
use super::{here, Field, Renderer, VoxelGame, REACH, RECENTER, STATE};

/// 走远了就重算，算好了交给渲染端。
pub(super) fn frame(gpu: &mut Renderer, game: &VoxelGame, wait: bool) {
    let changed = STATE.with_borrow_mut(|state| {
        let Some(state) = state else {
            return false;
        };
        let at = here(game);
        let mut inbox = state.feed.borrow_mut();
        configure(&mut inbox);
        if let Some(snapshot) = state.buildings.as_mut().and_then(|b| b.poll(game)) {
            if let Some(outer) = &mut state.outer {
                outer.refresh(snapshot.clone());
            }
            state.ask.builds = snapshot;
            state.paused = true;
        }
        // 回落时留两千格提前量。自由视角接近地面时仍给相机准备近景。
        let high = game.player().body.pos.y > state.sea as f64 + 8192.
            && state
                .flight
                .as_ref()
                .is_some_and(|f| f.high.unwrap_or(true));
        if high {
            if state.waiting {
                state.ask.current = std::sync::Arc::new(());
                state.waiting = false;
            }
            state.paused = true;
        } else if state.paused
            || (0..2).any(|i| at[i].abs_diff(state.center[i]) > coord(RECENTER) as u64)
        {
            state.paused = false;
            inbox.field = None;
            state.center = at;
            state.waiting = state.ask.send(at);
        }
        let radius = game.view_distance();
        // 本帧已提交区块按交点遮挡。半径不再替代提交状态。
        inbox.near = 0.;
        if let Some(surface) = &mut state.surface {
            surface.update(at, wait, high || state.motion.fast, &mut inbox);
        }
        inbox.floor = Some(game.loaded_floor() as f32 + 16.);
        let was = state.extended;
        if high {
            state.extended = true;
        } else if let Some(outer) = &mut state.outer {
            if let Some(rings) = outer.update(at, wait) {
                inbox.rings = Some(rings);
            }
            state.extended = outer.covers(at);
        }
        let previous = inbox.fog;
        inbox.fog = fog_range(radius, state.extended);
        // 近处水面比整格低 0.225。
        inbox.sea = (state.sea + 1) as f32 - 0.225;
        // 计算期间可能又跨过了阈值，只接收仍在请求的那张图。
        let origin = Field::origin_around(state.center);
        if let Some((_, field)) = state
            .ready
            .try_iter()
            .find(|(id, f)| id.strong_count() > 0 && f.origin == origin)
        {
            inbox.field = Some(field);
            state.waiting = false;
        }
        was != state.extended || previous != inbox.fog
    });
    if changed {
        crate::voxel_view::fit_fog(gpu, game.view_distance());
    }
}

pub(super) fn fog_range(radius_chunks: i32, extended: bool) -> [f32; 2] {
    let end = if extended { 3350. } else { REACH * 0.95 };
    [radius_chunks as f32 * 16. * 0.8, end]
}

/// 等到要的那张远景算好。
pub(super) fn wait(gpu: &mut Renderer, game: &VoxelGame) {
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state.as_mut().filter(|s| s.waiting) {
            let origin = Field::origin_around(state.center);
            if let Some((_, field)) = state
                .ready
                .iter()
                .find(|(id, f)| id.strong_count() > 0 && f.origin == origin)
            {
                state.feed.borrow_mut().field = Some(field);
                state.waiting = false;
            }
        }
    });
    frame(gpu, game, true);
}

pub(super) fn configure(inbox: &mut mw_horizon::Inbox) {
    thread_local! {
        static BEND:f32 = match std::env::var("MW_CURVATURE").as_deref() {
            Ok("positive") => 1./6_400_000.,
            Ok("negative") => -1./6_400_000.,
            _=>0.,
        };
    }
    inbox.controls = Some([BEND.with(|v| *v), 1., 1536., 1.]);
}
#[derive(Default)]
pub(super) struct Motion {
    last: Option<(glam::DVec3, f32)>,
    fast: bool,
}

impl Motion {
    // 以实际相机测量，包含自由视角。采用不同的进出阈值避免临界速度反复启停。
    fn observe(&mut self, eye: glam::DVec3, now: f32, limit: f32) -> bool {
        if let Some((prev, t)) = self.last {
            let dt = now - t;
            if dt > 0. {
                let gate = if self.fast { 0.8 * limit } else { limit };
                self.fast = prev.distance_squared(eye) > f64::from(gate * dt).powi(2);
            } else if dt < 0. {
                self.fast = false;
            }
        }
        self.last = Some((eye, now));
        self.fast
    }
}

pub(crate) fn prepare(frame: &mw_scene::scene::Frame<'_>, size: [u32; 2], wait: bool) {
    thread_local! {
        static SPEED: f32 = setting("MW_FAR_SPEED",50.,10.,300.);
        static MARGIN: f32 = setting("MW_FAR_MARGIN",15.,0.,60.);
    }
    fn setting(k: &str, default: f32, lo: f32, hi: f32) -> f32 {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(default)
            .clamp(lo, hi)
    }
    let fast = STATE.with_borrow_mut(|s| {
        s.as_mut().is_some_and(|state| {
            state
                .motion
                .observe(frame.eye, frame.seconds, SPEED.with(|v| *v))
        })
    });
    super::aerial::prepare(
        frame,
        size,
        wait,
        1. + MARGIN.with(|v| *v) / 100.,
        fast && !wait,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flight_pauses_detail_then_resumes() {
        let mut motion = Motion::default();
        let pos = glam::DVec3::X;
        assert!(!motion.observe(pos, 0., 50.));
        assert!(motion.observe(pos * 52., 1., 50.));
        assert!(motion.observe(pos * 95., 2., 50.));
        assert!(!motion.observe(pos * 105., 3., 50.));
        assert!(motion.observe(pos * 10000., 3.1, 50.));
        assert!(!motion.observe(pos * 10000., 3.2, 50.));
    }
}
