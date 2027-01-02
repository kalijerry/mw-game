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
        inbox.near = game.drawn_reach();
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
pub(crate) fn prepare(frame: &mw_scene::scene::Frame<'_>, size: [u32; 2], wait: bool) {
    super::aerial::prepare(frame, size, wait, 1.04, false);
}
