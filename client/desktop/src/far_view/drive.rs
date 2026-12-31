//! 只交付当前请求的完整地形，移动期间继续显示上一份。
use super::{coord, FarTerrain};
use super::{here, Field, Renderer, VoxelGame, REACH, RECENTER, STATE};

/// 走远了就重算，算好了交给渲染端。
pub(super) fn frame(gpu: &mut Renderer, game: &VoxelGame, wait: bool) {
    let changed = STATE.with_borrow_mut(|state| {
        let Some(state) = state else {
            return false;
        };
        let at = here(game);
        // 回落时留两千格提前量。自由视角接近地面时仍给相机准备近景。
        let high = game.player().body.pos.y > FarTerrain::SEA as f64 + 8192.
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
            state.feed.borrow_mut().field = None;
            state.center = at;
            state.waiting = state.ask.send(at);
        }
        let radius = game.view_distance();
        let mut inbox = state.feed.borrow_mut();
        // 刚传送完区块没到时，远景从实际画到的地方接手，不在视距边上切出一圈侧壁。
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
        inbox.fog = fog_range(radius, state.extended);
        // 近处水面比整格低 0.225。
        inbox.sea = (FarTerrain::SEA + 1) as f32 - 0.225;
        // 计算期间可能又跨过了阈值，只接收仍在请求的那张图。
        let origin = Field::origin_around(state.center);
        if let Some(field) = state.ready.try_iter().find(|f| f.origin == origin) {
            inbox.field = Some(field);
            state.waiting = false;
        }
        was != state.extended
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
            if let Some(field) = state.ready.iter().find(|f| f.origin == origin) {
                state.feed.borrow_mut().field = Some(field);
                state.waiting = false;
            }
        }
    });
    frame(gpu, game, true);
}
