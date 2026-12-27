//! 本地宿主的世界在加载页上先收脚下区块：和联机走同一条会话，收到能站人了再进游戏。
//!
//! 只改世界的事件当场装上；界面、背包这些归 [`Play`](super::Play) 管，攒着进游戏后照常处理。
//! 站位和游戏里一样上报：服务端认了位置才放开身边的区块。

mod glyphs;
use crate::voxel_app::players::report;
pub(super) use glyphs::HudGlyphs;
use mw_net::{NetSession, SessionEvent};
use mw_net_glue::{apply_world, Applied};
use mw_play::{LoadingReadiness, VoxelGame};
use mw_stream::StreamUpdate;
use std::time::{Duration, Instant};

/// 等这么久还没就绪就直接进游戏：读不出的区块或断线不能把人卡在加载页。
const LIMIT: Duration = Duration::from_secs(5);
const SYNC_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Default)]
pub(super) struct Warm {
    pub(super) glyphs: HudGlyphs,
    since: Option<Instant>,
    synced: Option<Instant>,
    /// 进游戏后交给 [`Play`](super::Play) 的事件。
    pub(super) held: Vec<Applied>,
}

pub(super) struct Step {
    pub(super) update: StreamUpdate,
    pub(super) progress: LoadingReadiness,
    /// 可以进游戏了（就绪或等够了）。
    pub(super) enter: bool,
}

impl Warm {
    pub(super) fn step(&mut self, game: &mut VoxelGame, session: &NetSession) -> Step {
        let since = *self.since.get_or_insert_with(Instant::now);
        for event in session.poll_frame_events() {
            match apply_world(game, session, event, None) {
                Applied::Done => {}
                Applied::Left(SessionEvent::HandshakeAccepted { .. }) => {}
                other => hold(&mut self.held, other),
            }
        }
        session.set_pose(game.remote_ready().then(|| report::pose(game, false)));
        // 进场事件到之前人还在原点，不算就绪。
        let update = game.loading_stream_step();
        let progress = game.loading_readiness();
        if self.synced.is_none_or(|t| t.elapsed() >= SYNC_INTERVAL) {
            self.synced = Some(Instant::now());
            session.set_loaded_chunks(game.loaded_chunks());
        }
        let ready = game.remote_ready() && progress.ready;
        Step {
            update,
            progress,
            enter: ready || since.elapsed() >= LIMIT,
        }
    }
}

/// 攒下一件事。连接状态只留最新的：进场事件之前的状态已经过时，进游戏后再照着处理，
/// “正在连接”会把已经就位的世界挂起，人走不动也转不了头。
fn hold(held: &mut Vec<Applied>, applied: Applied) {
    if matches!(
        applied,
        Applied::Spawned | Applied::Left(SessionEvent::StateChanged(_))
    ) {
        held.retain(|a| !matches!(a, Applied::Left(SessionEvent::StateChanged(_))));
    }
    held.push(applied);
}

#[cfg(test)]
mod tests;
