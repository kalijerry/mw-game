//! 换机位或换档后等区块和网格忙完。

use super::Bench;
use crate::voxel_view as view;
use mw_player::FrameInput;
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
        while calm < 30 {
            if Instant::now() >= deadline {
                return Err("等区块稳定超时".to_string());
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
            let now = self.world.game.loaded_chunks().len();
            let arriving = std::mem::replace(&mut loaded, now) != now;
            calm = if quiet && !spaces && !busy && !arriving {
                calm + 1
            } else {
                0
            };
            if calm == 0 {
                busy_until = start.elapsed();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(busy_until)
    }
}
