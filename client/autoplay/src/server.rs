//! 代玩接着服务时多出来的动作：发命令等回执、重新取容器内容、请求重生。
//! 不接服务时这里什么都不做。

use crate::bot::{Bot, Stuck, DT};
use crate::link::Link;
use mw_net_glue::window_cmd;
use mw_play::{Action, FrameOutput};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::path::Path;

/// 等服务端的回话最多走几帧。
const PATIENCE: u32 = 2000;

impl Bot {
    /// 同 [`Self::spawn`]，但世界交给进程内服务开，动作和读取都走联机那条路。
    pub fn spawn_hosted(dir: &Path, seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        let (link, game) = Link::open(dir, seed, cfg)?;
        let mut bot = Self::start(game, Some(Box::new(link)));
        // 等服务端放人进场。
        for _ in 0..3000 {
            if bot.game.remote_ready() {
                bot.wait(1.0);
                bot.diary = Default::default();
                return Ok(bot);
            }
            bot.raw_frame(&FrameInput::default(), DT);
        }
        Err("进程内服务一直没放人进场".into())
    }

    /// 存档；接着服务时由服务端写。
    pub fn save(&mut self) -> Result<(), String> {
        match &self.link {
            Some(link) => link.save(),
            None => self.game.save(),
        }
    }

    /// 一帧之前：收下服务端发来的东西。
    pub(crate) fn receive(&mut self) {
        if let Some(link) = &mut self.link {
            link.net.receive(&mut self.game, &self.items, &mut self.inv);
        }
    }

    /// 一帧之后：把这帧的操作交给服务端。
    pub(crate) fn send(&mut self, out: &FrameOutput, dt: f32) {
        if let Some(link) = &mut self.link {
            if let Err(e) = link.after(&mut self.game, out, dt) {
                panic!("接不上进程内服务：{e}");
            }
        }
    }

    /// 不动地走帧，直到 `done`。等太久返回 `false`。
    pub(crate) fn frames_until(&mut self, mut done: impl FnMut(&Link) -> bool) -> bool {
        for _ in 0..PATIENCE {
            if self.link.as_ref().is_none_or(|l| done(l)) {
                return true;
            }
            self.tick(FrameInput::default());
        }
        false
    }

    /// 等在途的命令和右键开窗都有结论。
    pub(crate) fn await_server(&mut self) {
        if !self.frames_until(|l| l.opening.is_none() && l.net.pending.is_empty()) {
            let detail = if let Some(link) = self.link.as_mut() {
                let info = format!(
                    "opening={:?}, pending={}",
                    link.opening,
                    link.net.pending.len()
                );
                link.abort_opening(&mut self.game);
                info
            } else {
                String::new()
            };
            self.diary.note(format!("服务端的回话一直没到（{detail}）"));
        }
    }

    /// 接着服务时的窗口动作：发命令、等回执和新背包，开着的容器重新取一次。
    pub(crate) fn click_server(&mut self, action: Action) -> Result<(), Stuck> {
        let aim = self.game.throw_aim();
        let cmd =
            window_cmd(action.clone(), aim).ok_or_else(|| format!("发不出的操作 {action:?}"))?;
        self.await_server();
        let Some(link) = self.link.as_mut() else {
            return Err("没有接着服务".into());
        };
        // 动哪只容器就看哪只：中途可能去开过别的箱子。
        if let Action::Container { pos, .. } = &action {
            link.boxed = Some(BlockPos::new(pos[0], pos[1], pos[2]));
        }
        let seen = link.net.inventories;
        let key = link.net.command(cmd).ok_or("会话已经断开")?;
        self.frames_until(|l| l.net.outcomes.contains_key(&key));
        let outcome = self.link.as_mut().and_then(|l| l.net.outcomes.remove(&key));
        // 背包随后单独下发；什么都没变的操作不会发，等几帧就算了。
        for _ in 0..12 {
            if self.link.as_ref().is_none_or(|l| l.net.inventories != seen) {
                break;
            }
            self.tick(FrameInput::default());
        }
        self.refresh_box();
        match outcome {
            Some(Ok(())) => Ok(()),
            Some(Err(e)) => Err(format!("操作被拒 {action:?}：{e}")),
            None => Err(format!("操作没有回执 {action:?}")),
        }
    }

    /// 收到过几次砂床内容；开砂床前记下，交给 [`Self::await_bed`]。
    pub(crate) fn beds_seen(&self) -> u64 {
        self.link.as_ref().map_or(0, |l| l.net.beds)
    }

    /// 刚开的砂床等服务端回了内容再动手，晚到的回话会把挖好的槽盖掉。
    pub(crate) fn await_bed(&mut self, seen: u64) {
        if !self.frames_until(|l| l.net.beds != seen) {
            self.diary.note("服务端的砂床内容一直没到");
        }
    }

    /// 刚开的容器等内容到手再看，不然读到的是“没有这只箱子”。
    pub(crate) fn await_box(&mut self) {
        if !self.frames_until(|l| l.net.chest_wait == 0) {
            self.diary.note("服务端的容器内容一直没到");
        }
    }

    /// 开着的容器向服务端重新要一次内容，装好才返回。
    pub(crate) fn refresh_box(&mut self) {
        let Some(link) = self.link.as_mut() else {
            return;
        };
        let Some(at) = link.boxed else {
            return;
        };
        link.since_box = 0;
        link.net.query_chest([at.x, at.y, at.z]);
        for _ in 0..50 {
            self.tick(FrameInput::default());
            let Some(link) = self.link.as_ref() else {
                return;
            };
            if link.net.chest_wait == 0 {
                return;
            }
        }
    }

    /// 发一条机器命令并等回执。
    pub(crate) fn order(
        &mut self,
        at: BlockPos,
        kind: u8,
        item: &str,
        count: u32,
    ) -> Result<(), Stuck> {
        self.await_server();
        let link = self.link.as_mut().ok_or("没有接着服务")?;
        let key = link
            .net
            .factory([at.x, at.y, at.z], kind, item, count)
            .ok_or("会话已经断开")?;
        self.frames_until(|l| l.net.outcomes.contains_key(&key));
        let outcome = self.link.as_mut().and_then(|l| l.net.outcomes.remove(&key));
        outcome.unwrap_or_else(|| Err("机器命令没有回执".into()))
    }

    /// 重生：联机要请服务端办，等回执和落点。
    pub(crate) fn revive(&mut self) {
        if self.link.is_none() {
            self.game.respawn();
        } else {
            self.game.request_remote_respawn();
            self.await_server();
        }
        for _ in 0..20 {
            self.raw_frame(&FrameInput::default(), DT);
        }
    }
}
