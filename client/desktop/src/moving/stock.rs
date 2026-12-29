//! 机器造型的形状库：全部造型一次拼好网格要一两秒，游戏里放到后台线程上拼，窗口线程不等它。

use mw_play::VoxelGame;
use mw_scene::voxel::rig::crowd::Crowd;
use std::thread::JoinHandle;

#[derive(Default)]
pub(crate) enum Stock {
    /// 没有提前开始。第一次要用时当场建，离屏截图靠它保证第一张就有机器。
    #[default]
    Idle,
    Building(JoinHandle<Crowd>),
    /// 材质包没有造型时是空的。
    Ready(Option<Box<Crowd>>),
}

impl Stock {
    /// 开始在后台建。
    pub(crate) fn begin(game: &VoxelGame) -> Self {
        let Some(job) = game.rig_crowd() else {
            return Self::Ready(None);
        };
        // 只记进录制。分段耗时会算到窗口线程当时那一帧头上。
        let work = move || {
            let _zone = mw_telemetry::trace::Span::named("load.rigs");
            job()
        };
        let thread = std::thread::Builder::new().name("load-rigs".into());
        // 开不了线程时留到第一次用再建：停一下，总比整局看不到机器好。
        thread.spawn(work).map_or(Self::Idle, Self::Building)
    }

    /// 后台的活做完了，不论成没成。
    pub(crate) fn done(&self) -> bool {
        !matches!(self, Self::Building(thread) if !thread.is_finished())
    }

    /// 后台还没建好时是 `None`，不等。
    pub(super) fn get(&mut self, game: &VoxelGame) -> Option<&mut Crowd> {
        if !self.done() {
            return None;
        }
        *self = match std::mem::take(self) {
            Self::Idle => Self::Ready(game.rig_crowd().map(|job| Box::new(job()))),
            Self::Building(thread) => Self::Ready(thread.join().ok().map(Box::new)),
            ready => ready,
        };
        match self {
            Self::Ready(crowd) => crowd.as_deref_mut(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "factory")]
    #[test]
    fn shapes_built_in_the_background_match_those_built_on_the_spot() {
        let (models, _) = crate::voxel_pack::models();
        let game = crate::test_game::blank(&models);
        let mut early = Stock::begin(&game);
        assert!(
            matches!(early, Stock::Building(_)),
            "建的活不在当前线程上做"
        );
        // 线程可能刚好在两次查看之间建完，所以拿到了就停，不能断言拿不到。
        while early.get(&game).is_none() {
            assert!(matches!(early, Stock::Building(_)), "没建好就不给，也不等");
            std::thread::yield_now();
        }
        let count = |stock: &mut Stock| {
            let shapes = stock.get(&game).expect("仓库自带材质包有造型").shapes();
            let points: usize = shapes.iter().map(|s| s.vertices.len()).sum();
            (shapes.len(), points)
        };
        assert_eq!(count(&mut early), count(&mut Stock::default()));
    }
}
