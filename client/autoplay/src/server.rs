//! 代玩和服务打交道的动作：开局、发命令等回执、重新取容器内容、请求重生。

use crate::bot::{Bot, Stuck, DT};
use crate::link::{Link, Start};
use mw_net::VaultOp;
use mw_net_glue::window_cmd;
use mw_play::{Action, FrameOutput};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::path::Path;

/// 等服务端的回话最多走几帧。
const PATIENCE: u32 = 2000;

impl Bot {
    /// 用默认玩法包在空目录 `dir` 里新开一局生存，等脚下的地形载入。世界由进程内服务开，
    /// 动作和读取都走联机那条路。
    pub fn spawn(dir: &Path, seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        Self::spawn_mode(dir, seed, cfg, Start::Full)
    }

    /// 在空目录 `dir` 里新开一局轻量版生存。
    pub fn spawn_light(dir: &Path, seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        Self::spawn_mode(dir, seed, cfg, Start::Light)
    }

    /// 开一个空岛版新世界。
    pub fn spawn_sky(dir: &Path, seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        let mut bot = Self::spawn_mode(dir, seed, cfg, Start::Sky)?;
        bot.sky = true;
        bot.book.island(&bot.game, &bot.items, &bot.recipes);
        Ok(bot)
    }

    /// 用纯底座（`packs: Some(vec![])`，零可选玩法包）在空目录 `dir` 里新开一局生存。
    pub fn spawn_base(dir: &Path, seed: i64, cfg: StreamConfig) -> Result<Self, String> {
        Self::spawn_mode(dir, seed, cfg, Start::Base)
    }

    fn spawn_mode(dir: &Path, seed: i64, cfg: StreamConfig, start: Start) -> Result<Self, String> {
        let (link, game) = Link::open_mode(dir, seed, cfg, start)?;
        let mut bot = Self::start(game, Box::new(link));
        bot.seed = seed;
        // 等服务端放人进场。
        for _ in 0..3000 {
            if bot.game.remote_ready() {
                bot.wait(1.0);
                bot.diary = Default::default();
                if start == Start::Base {
                    bot.request_mainline();
                }
                return Ok(bot);
            }
            bot.raw_frame(&FrameInput::default(), DT);
        }
        Err("进程内服务一直没放人进场".into())
    }

    /// 限定最多按几倍速跑；`None` 能多快就多快。
    pub fn set_rate(&mut self, rate: Option<f64>) {
        self.link.rate = rate;
    }

    /// 触发后台拉取一轮 `MWM2` 只读主线进度快照。
    pub fn request_mainline(&self) {
        self.link.net.request_mainline();
    }

    /// 读取当前玩家可见的只读底座四幕主线 HUD 状态。
    pub fn mainline_view(&self) -> &mw_play::MainlineHudState {
        self.link.net.mainline_view(&self.game)
    }

    /// 存档，由服务端写。
    pub fn save(&mut self) -> Result<(), String> {
        self.link.save()
    }

    /// 一帧之前：收下服务端发来的东西。
    pub(crate) fn receive(&mut self) {
        self.link
            .net
            .receive(&mut self.game, &self.items, &mut self.inv);
    }

    /// 一帧之后：把这帧的操作交给服务端。
    pub(crate) fn send(&mut self, out: &FrameOutput, dt: f32) {
        if let Err(e) = self.link.after(&mut self.game, out, dt) {
            panic!("接不上进程内服务：{e}");
        }
    }

    /// 不动地走帧，直到 `done`。等太久返回 `false`。
    pub(crate) fn frames_until(&mut self, mut done: impl FnMut(&Link) -> bool) -> bool {
        for _ in 0..PATIENCE {
            if done(&self.link) {
                return true;
            }
            self.tick(FrameInput::default());
        }
        false
    }

    /// 等在途的命令和右键开窗都有结论。
    pub(crate) fn await_server(&mut self) {
        if !self.frames_until(|l| l.opening.is_none() && l.net.pending.is_empty()) {
            let detail = format!(
                "opening={:?}, pending={}",
                self.link.opening,
                self.link.net.pending.len()
            );
            self.link.abort_opening(&mut self.game);
            self.diary.note(format!("服务端的回话一直没到（{detail}）"));
        }
    }

    /// 窗口动作：发命令、等回执和新背包，开着的容器重新取一次。
    pub(crate) fn click_server(&mut self, action: Action) -> Result<(), Stuck> {
        let aim = self.game.throw_aim();
        let cmd =
            window_cmd(action.clone(), aim).ok_or_else(|| format!("发不出的操作 {action:?}"))?;
        self.await_server();
        let link = &mut self.link;
        // 动哪只容器就看哪只：中途可能去开过别的箱子。
        if let Action::Container { pos, .. } = &action {
            link.boxed = Some(BlockPos::new(pos[0], pos[1], pos[2]));
        }
        let seen = link.net.inventories;
        let key = link.net.command(cmd).ok_or("会话已经断开")?;
        self.frames_until(|l| l.net.outcomes.contains_key(&key));
        let outcome = self.link.net.outcomes.remove(&key);
        // 背包随后单独下发；什么都没变的操作不会发，等几帧就算了。
        for _ in 0..12 {
            if self.link.net.inventories != seen {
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
        self.link.net.beds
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
        let link = &mut self.link;
        let Some(at) = link.boxed else {
            return;
        };
        link.since_box = 0;
        link.net.query_chest([at.x, at.y, at.z]);
        for _ in 0..50 {
            self.tick(FrameInput::default());
            if self.link.net.chest_wait == 0 {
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
        let link = &mut self.link;
        let key = link
            .net
            .factory([at.x, at.y, at.z], kind, item, count)
            .ok_or("会话已经断开")?;
        self.frames_until(|l| l.net.outcomes.contains_key(&key));
        let outcome = self.link.net.outcomes.remove(&key);
        outcome.unwrap_or_else(|| Err("机器命令没有回执".into()))
    }

    /// 对 `at` 处的库网方块做一个操作并等回执，拒绝时带上服务端的原因。
    pub(crate) fn vault_order(&mut self, at: BlockPos, op: VaultOp) -> Result<(), Stuck> {
        // 服务端只认够得着、看得见的目标。
        self.face(at)?;
        self.wait(0.5);
        self.await_server();
        let what = format!("{op:?}");
        let key = self.link.net.vault_op([at.x, at.y, at.z], op);
        let key = key.ok_or("会话已经断开")?;
        self.frames_until(|l| l.net.outcomes.contains_key(&key));
        let outcome = self.link.net.outcomes.remove(&key);
        for _ in 0..12 {
            self.tick(FrameInput::default());
        }
        match outcome {
            Some(Ok(())) => Ok(()),
            Some(Err(e)) => Err(format!("库网操作被拒 {what}：{e}")),
            None => Err(format!("库网操作没有回执 {what}")),
        }
    }

    /// 本机玩家各任务完成过几轮。
    pub(crate) fn quest_rounds(&mut self, ids: &[&str]) -> Result<Vec<u32>, Stuck> {
        self.link.net.quest_rounds(ids)
    }

    /// 重生：请服务端办，等回执和落点。
    pub(crate) fn revive(&mut self) {
        self.game.request_remote_respawn();
        self.await_server();
        for _ in 0..20 {
            self.raw_frame(&FrameInput::default(), DT);
        }
    }
}
