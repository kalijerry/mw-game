//! 换机位或换档后等区块和网格忙完。

use super::Bench;
use crate::voxel_view as view;
use mw_player::FrameInput;
use mw_world::BlockPos;
use std::time::{Duration, Instant};

const SETTLE_LIMIT: Duration = Duration::from_secs(300);

impl Bench<'_> {
    /// 推进到区块生成、光照、网格都空闲。游戏时间步长为零，机位和世界不动。
    /// 返回到最后一次还有活为止用了多久，不含确认空闲的那一段。
    pub(super) fn settle(&mut self) -> Result<Duration, String> {
        // 换档会重新安装远景，跨机位也可能切换高度场。等后台算完再预热。
        crate::top_effects::ready(self.gpu, &self.world.game);
        let start = Instant::now();
        let deadline = start + SETTLE_LIMIT;
        let mut busy_until = Duration::ZERO;
        let mut calm = 0;
        let mut loaded = 0;
        let mut pending = String::new();
        let mut next_report = start + Duration::from_secs(10);
        while calm < 30 {
            if Instant::now() >= deadline {
                return Err(format!("等区块稳定超时{pending}"));
            }
            let mut out = self.world.frame(&FrameInput::default(), 0.);
            let quiet = out.meshes.is_empty();
            crate::top_effects::sync(self.gpu, &self.world.game);
            let spaces = view::upload(self.gpu, &mut self.world.game, &mut out);
            let s = self.world.game.stats();
            let busy = s.generating + s.meshing + s.lighting > 0;
            let busy = busy || crate::voxel_grid::busy();
            if !quiet || spaces || busy {
                // 稳定前还不画帧，及时提交积压的网格和体素数据。
                self.gpu.flush();
            }
            // 区块是服务端陆续发来的，个数不再变才算到齐。
            let now = s.loaded;
            let arriving = std::mem::replace(&mut loaded, now) != now;
            calm = if quiet && !spaces && !busy && !arriving {
                calm + 1
            } else {
                0
            };
            // 服务端的两批回复之间也可能空闲。只在安静后核对全视距，避免每帧遍历几万个区块。
            // 缺块反复重试时可能始终没有安静的 30 帧，也要能看到卡在哪。
            let diagnose = Instant::now() >= next_report;
            if self.world_view.is_some() && (calm == 30 || diagnose) {
                let game = &self.world.game;
                let targets = game.target_chunks();
                let (ready, present, meshed) =
                    mw_play::bench::probe::all_targets_ready(game, &targets);
                if !ready || !game.stream_is_idle() {
                    pending = format!(
                        "（目标 {}，已加载 {present}，已网格化 {meshed}）",
                        targets.len()
                    );
                    if diagnose {
                        let chunk = |at| {
                            let cell = mw_player::cell_at(at);
                            BlockPos::new(cell.x, cell.y, cell.z).chunk()
                        };
                        let feet = chunk(game.player().body.pos);
                        let eye = chunk(game.player().camera().eye);
                        eprintln!("等待普通世界区块{pending}，脚底 {feet:?}，视点 {eye:?}，生成 {}，待网格化 {}，网格化 {}，光照 {}",
                            s.generating, s.waiting_to_mesh, s.meshing, s.lighting);
                    }
                    calm = 0;
                }
                if diagnose {
                    next_report = Instant::now() + Duration::from_secs(15);
                }
            }
            if calm == 0 {
                busy_until = start.elapsed();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(busy_until)
    }
}
