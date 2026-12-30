//! 自动玩家的帧推进与等待辅助：底层帧交换、借出背包、等待地形载入与空等。

use super::{Bot, DT};
use mw_play::{FrameOutput, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use std::time::Duration;

impl Bot {
    pub(crate) fn raw_frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        self.receive();
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        let out = self.game.frame_with(input, dt, &mut s);
        self.send(&out, dt);
        out
    }

    /// 借出背包，给机器窗口之类要背包的入口用。
    pub fn with_survival<R>(
        &mut self,
        f: impl FnOnce(&mut VoxelGame, &mut Survival<'_>) -> R,
    ) -> R {
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        f(&mut self.game, &mut s)
    }

    /// 等脚边的地形载入，不算游戏时间。
    pub fn await_ground(&mut self) {
        for _ in 0..5000 {
            let c = self.cell();
            let missing = (-1..=1).any(|x| {
                (-1..=1).any(|y| {
                    (-1..=1).any(|z| {
                        self.game
                            .block(c.offset([x * 16, y * 16, z * 16]))
                            .is_none()
                    })
                })
            });
            if !missing {
                return;
            }
            self.raw_frame(&FrameInput::default(), 0.0);
            std::thread::sleep(Duration::from_millis(2));
        }
        self.diary.note("脚边的地形十秒还没载入");
    }

    /// 什么也不做，等 `secs` 秒。
    pub fn wait(&mut self, secs: f32) {
        for _ in 0..(secs / DT).ceil() as u32 {
            self.tick(FrameInput::default());
        }
    }
}
