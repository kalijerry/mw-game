//! 接进程内服务玩（`--hosted`）：收发、服务端世界的推进，和画面这边本来由界面做的事——
//! 开箱开炉后取内容、右键机器后按内容执行、死后请求重生。不接服务时这里什么都不做。

use crate::bot::{Bot, Stuck, DT};
use crate::path::mid;
use mw_net_glue::{window_cmd, Headless};
use mw_play::{Action, FrameOutput, LockWindow, QuickReply, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::path::Path;
use std::time::{Duration, Instant};

/// 使用方块的工厂命令编码。
const USE: u8 = 5;
/// 开着的容器隔几帧向服务端要一次内容。
const BOX_EVERY: u32 = 20;
/// 离开着的容器超过这么远就当窗口关了。
const BOX_REACH: f32 = 8.0;
/// 等服务端的回话最多走几帧。
const PATIENCE: u32 = 2000;
/// 一帧至少占的墙钟时间。会话线程要趁这段时间收发；服务端按步子之间的墙钟间隔核对走得
/// 快不快，跑得比这快，正常走路会被当成超速拉回去。
const FRAME: Duration = Duration::from_millis(16);

/// 接着的服务。
pub(crate) struct Link {
    pub(crate) net: Headless,
    dir: std::path::PathBuf,
    /// 最近打开的箱子或熔炉。
    boxed: Option<BlockPos>,
    since_box: u32,
    /// 右键过、还没回话的机器。
    opening: Option<BlockPos>,
    /// 还没推进服务端世界的空帧数。
    idle: u32,
    /// 上一帧做完的时刻。
    last: Instant,
}

impl Link {
    /// 建好新世界后交给进程内服务开。
    pub(crate) fn open(
        dir: &Path,
        seed: i64,
        cfg: StreamConfig,
    ) -> Result<(Self, VoxelGame), String> {
        let mut made = VoxelGame::open(Some(dir.to_owned()), seed, cfg.clone())?;
        made.save()?;
        drop(made);
        let (net, game) = Headless::open(dir, cfg, false)?;
        let link = Self {
            net,
            dir: dir.to_owned(),
            boxed: None,
            since_box: 0,
            opening: None,
            idle: 0,
            last: Instant::now(),
        };
        Ok((link, game))
    }

    /// 一帧之后：接住右键开出的窗口，发出操作，世界走一拍。
    pub(crate) fn after(
        &mut self,
        game: &mut VoxelGame,
        out: &FrameOutput,
        dt: f32,
    ) -> Result<(), String> {
        if let Some(at) = out.chest.or(out.furnace) {
            self.boxed = Some(at);
            self.net.query_chest([at.x, at.y, at.z]);
            self.since_box = 0;
        }
        if let Some(at) = out.opened {
            self.opening = Some(at);
            self.net.query_machine([at.x, at.y, at.z]);
        }
        self.answer(game)?;
        self.net.send(game, dt);
        // 只等区块的空帧不算时间，但隔一阵也推一拍，免得服务端停着不动。
        self.idle += 1;
        if dt > 0.0 || self.idle >= 25 {
            self.idle = 0;
            self.net.tick()?;
        }
        // 走开了就当窗口关了：离远以后那一格认不出是什么，回话也不能乱装。
        let me = game.player().body.pos.as_vec3();
        if self
            .boxed
            .is_some_and(|at| me.distance(mid(at)) > BOX_REACH)
        {
            self.boxed = None;
        }
        if dt > 0.0 {
            self.since_box += 1;
            if let Some(at) = self.boxed.filter(|_| self.since_box >= BOX_EVERY) {
                if self.net.pending.is_empty() {
                    self.since_box = 0;
                    self.net.query_chest([at.x, at.y, at.z]);
                }
            }
        }
        std::thread::sleep(FRAME.saturating_sub(self.last.elapsed()));
        self.last = Instant::now();
        self.net.lost.clone().map_or(Ok(()), Err)
    }

    /// 处理到手的容器和机器内容。
    fn answer(&mut self, game: &mut VoxelGame) -> Result<(), String> {
        if let Some((pos, data)) = self.net.chest.take() {
            let at = BlockPos::new(pos[0], pos[1], pos[2]);
            if self.boxed != Some(at) {
                // 迟到的回话，人已经走了。
            } else if game.is_furnace_block(at) {
                game.install_remote_furnace(at, &data)?;
            } else {
                let (_, data) = LockWindow::window(&data)?;
                game.install_remote_chest(at, data)?;
            }
        }
        let Some(at) = self.opening else {
            return Ok(());
        };
        let pos = [at.x, at.y, at.z];
        let Some((_, data)) = self.net.machine.take_if(|(p, _)| *p == pos) else {
            return Ok(());
        };
        self.opening = None;
        // 和桌面端一样：先看右键时记下的快速操作，不是机器就改发一次“使用方块”。
        match game.remote_quick(at, data.as_deref()) {
            QuickReply::Done { cmds, .. } => {
                for c in cmds {
                    self.net.factory(pos, c.kind, &c.item, c.count);
                }
            }
            QuickReply::Open if data.is_none() => {
                self.net.factory(pos, USE, "use", 1);
            }
            QuickReply::Open => {}
        }
        Ok(())
    }

    /// 写盘。
    pub(crate) fn save(&self) -> Result<(), String> {
        self.net.save(&self.dir)
    }
}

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
            self.diary.note("服务端的回话一直没到");
        }
    }

    /// 接着服务时的窗口动作：发命令、等回执和新背包，开着的容器重新取一次。
    pub(crate) fn click_server(&mut self, action: Action) -> Result<(), Stuck> {
        let aim = self.game.throw_aim();
        let cmd = window_cmd(action, aim).ok_or_else(|| format!("发不出的操作 {action:?}"))?;
        self.await_server();
        let Some(link) = self.link.as_mut() else {
            return Err("没有接着服务".into());
        };
        // 动哪只容器就看哪只：中途可能去开过别的箱子。
        if let Action::Container { pos, .. } = action {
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
