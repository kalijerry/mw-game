//! 会话接本地宿主：每帧前后与进程内服务收发，动作、指令和窗口内容都经服务端。
//! 直接跑旧单机（`classic`）时这里什么都不做。

use crate::session::{OpenOptions, Session};
use mw_net_glue::{window_cmd, Headless};
use mw_play::{Action, FrameOutput, LockWindow, MachineWindow, PipeWindow, QuickReply, VoxelGame};
use mw_player::FrameInput;
use mw_playtest::AgentProfile;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::path::Path;
use std::time::{Duration, Instant};

/// 使用方块的工厂命令编码。
const USE: u8 = 5;
/// 回执到手后再等几帧收背包。
const TRAILING: u32 = 6;
/// 等服务端的回话最多走几帧。
const PATIENCE: u32 = 2000;
/// 走时间的一帧至少占的墙钟时间（16 ms）。
///
/// 服务端按活动步子之间的墙钟间隔核对玩家移动速度，跑得更快会被判定为超速。
/// 单机思考暂停只发生在 `agent.act` / `agent.wait` 调用间隙（期间不推进 `dt > 0`），
/// 一旦进入活动拍推进，仍必须遵守该最小墙钟节拍，不能绕过服务端速度校验。
pub const FRAME: Duration = Duration::from_millis(16);

/// 接着的服务。
pub(crate) struct Host {
    pub(crate) net: Headless,
    /// 右键过、还没回话的机器。
    opening: Option<BlockPos>,
    /// 走过的时间，毫秒；不算等回话时服务端多走的拍。
    played_ms: u64,
    last: Instant,
    /// 传给 [`Headless::open`] 的作弊开关快照（`authentic` 为 `false`，`dev` 为 `true`）。
    cheats: bool,
}

impl Host {
    pub(crate) fn open(
        dir: &Path,
        cfg: StreamConfig,
        profile: AgentProfile,
    ) -> Result<(Self, VoxelGame), String> {
        // 仅 dev 模式开启本地宿主作弊；authentic 模式必须传 false 由服务端硬拒作弊指令。
        let cheats = crate::profile::cheats_enabled(profile);
        let (net, game) = Headless::open(dir, cfg, cheats)?;
        let host = Self {
            net,
            opening: None,
            played_ms: 0,
            last: Instant::now(),
            cheats,
        };
        Ok((host, game))
    }

    /// 打开或创建存档目录；未指定时在系统临时目录分配并在退出时清理。
    pub(crate) fn prepare_save_dir(
        dir: Option<&Path>,
        seq: u64,
    ) -> Result<(std::path::PathBuf, Option<std::path::PathBuf>), String> {
        match dir {
            Some(d) => {
                std::fs::create_dir_all(d).map_err(|e| format!("无法创建存档目录：{e}"))?;
                Ok((d.to_path_buf(), None))
            }
            None => {
                let tmp = std::env::temp_dir()
                    .join(format!("mw-agent-world-{}-{seq}", std::process::id()));
                let _ = std::fs::remove_dir_all(&tmp);
                std::fs::create_dir_all(&tmp).map_err(|e| format!("无法创建临时目录：{e}"))?;
                Ok((tmp.clone(), Some(tmp)))
            }
        }
    }

    pub(crate) const fn cheats(&self) -> bool {
        self.cheats
    }

    /// 一帧之后：接住右键开出的窗口，发出操作；走时间的帧让世界走一拍。
    pub(crate) fn after(
        &mut self,
        game: &mut VoxelGame,
        out: &FrameOutput,
        dt: f32,
    ) -> Result<(), String> {
        if let Some(at) = out.chest.or(out.furnace) {
            self.net.query_chest([at.x, at.y, at.z]);
        }
        if let Some(at) = out.opened {
            self.opening = Some(at);
            self.net.query_machine([at.x, at.y, at.z]);
        }
        self.answer(game)?;
        self.net.send(game, dt);
        if dt > 0.0 {
            self.net.tick()?;
            self.played_ms += (f64::from(dt) * 1000.0).round() as u64;
            std::thread::sleep(FRAME.saturating_sub(self.last.elapsed()));
            self.last = Instant::now();
        }
        self.net.lost.clone().map_or(Ok(()), Err)
    }

    /// 装上到手的容器内容；右键的机器按回话决定要不要改发“使用方块”。
    fn answer(&mut self, game: &mut VoxelGame) -> Result<(), String> {
        if let Some((pos, data)) = self.net.chest.take() {
            let at = BlockPos::new(pos[0], pos[1], pos[2]);
            if game.is_furnace_block(at) {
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

    fn settled(&self) -> bool {
        self.opening.is_none() && self.net.pending.is_empty() && self.net.chest_wait == 0
    }
}

impl Session {
    /// 游戏时间，毫秒。接着服务时画面这边没有时钟，按走过的帧算。
    pub fn clock_ms(&self) -> u64 {
        self.host
            .as_ref()
            .map_or_else(|| self.game.clock_ms(), |h| h.played_ms)
    }

    /// 切换世界（关闭旧局、存档后打开新局，并保留当前回放录制器）。
    pub fn replace_world(&mut self, opts: &OpenOptions) -> Result<(), String> {
        let _ = self.save();
        let replay = self.replay.take();
        let next = Self::open(opts)?;
        *self = next;
        if replay.is_some() {
            self.replay = replay;
        }
        Ok(())
    }

    /// 进场后让服务端把模式、物品和场景布置好；旧单机在开局时已经装过。
    pub(crate) fn enter_host(
        &mut self,
        opts: &OpenOptions,
        trial: Option<&mw_trials::Trial>,
    ) -> Result<(), String> {
        if self.host.is_none() {
            return Ok(());
        }
        self.await_ground();
        let lines = match trial {
            Some(t) => t.commands(),
            None if opts.creative => vec!["/gamemode creative".to_owned()],
            None => Vec::new(),
        };
        for line in lines {
            if let Err(e) = self.server_line(&line) {
                self.note(format!("进场指令没成：{line}：{e}"));
            }
        }
        self.sync();
        Ok(())
    }

    /// 不动地收发、服务端照常走拍，直到 `done`。等太久返回 `false`。
    pub(crate) fn await_host(&mut self, mut done: impl FnMut(&Session) -> bool) -> bool {
        for _ in 0..PATIENCE {
            if self.host.is_none() || done(self) {
                return true;
            }
            let out = self.raw_frame(&FrameInput::default(), 0.0);
            self.record_output(&out);
            self.last_out = Some(out);
            if let Some(Err(e)) = self.host.as_ref().map(|h| h.net.tick()) {
                self.note(e);
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }

    /// 等在途的操作和开窗都有结论。
    pub(crate) fn sync(&mut self) {
        // 背包在回执之后单独下发：结清后再走几帧。
        let mut extra = 0;
        if !self.await_host(|s| {
            extra += u32::from(s.host.as_ref().is_none_or(Host::settled));
            extra > TRAILING
        }) {
            self.note("服务端的回话一直没到".to_owned());
        }
    }

    pub(crate) fn note(&mut self, text: String) {
        let t_ms = self.clock_ms();
        self.events.push(t_ms, "notice", text);
    }

    /// 发一行指令并等回执：成败和服务端原话。
    pub(crate) fn server_line(&mut self, line: &str) -> Result<String, String> {
        let host = self.host.as_mut().ok_or("没有接着服务")?;
        host.net.replies.clear();
        host.net.server_command(line.to_owned());
        self.await_host(|s| s.host.as_ref().is_none_or(|h| !h.net.replies.is_empty()));
        let reply = self.host.as_mut().and_then(|h| h.net.replies.pop());
        match reply {
            Some((true, said)) => Ok(said),
            Some((false, said)) => Err(said),
            None => Err(format!("指令没有回执：{line}")),
        }
    }

    /// 窗口动作：发命令、等回执和新背包。
    pub(crate) fn server_action(&mut self, action: Action) -> Result<(), String> {
        let cmd = window_cmd(action.clone(), self.game.throw_aim())
            .ok_or_else(|| format!("本地宿主里发不出这个操作：{action:?}"))?;
        self.sync();
        let host = self.host.as_mut().ok_or("没有接着服务")?;
        let seen = host.net.inventories;
        let key = host.net.command(cmd).ok_or("会话已经断开")?;
        self.await_host(|s| {
            s.host
                .as_ref()
                .is_none_or(|h| h.net.outcomes.contains_key(&key))
        });
        let outcome = self.host.as_mut().and_then(|h| h.net.outcomes.remove(&key));
        // 背包随后单独下发；什么都没变的操作不会发，等几帧就算了。
        let mut frames = 0;
        self.await_host(|s| {
            frames += 1;
            frames > 12 || s.host.as_ref().is_none_or(|h| h.net.inventories != seen)
        });
        outcome.unwrap_or_else(|| Err("操作没有回执".into()))
    }

    /// 打开着的箱子或熔炉重新向服务端要一次内容。
    pub(crate) fn refresh_box(&mut self, at: BlockPos) {
        if let Some(host) = &mut self.host {
            host.net.query_chest([at.x, at.y, at.z]);
            self.sync();
        }
    }

    /// 向服务端要一台机器的窗口内容。
    pub(crate) fn server_machine(&mut self, at: BlockPos) -> Option<MachineWindow> {
        self.sync();
        let pos = [at.x, at.y, at.z];
        self.host.as_mut()?.net.query_machine(pos);
        self.await_host(|s| {
            s.host
                .as_ref()
                .is_none_or(|h| h.net.machine.as_ref().is_some_and(|(p, _)| *p == pos))
        });
        let (_, data) = self.host.as_mut()?.net.machine.take()?;
        let data = data?;
        let (_, data) = LockWindow::window(&data).ok()?;
        let inner = PipeWindow::split_covers(data).map_or(data, |(_, d)| d);
        MachineWindow::decode(inner).ok()
    }
}
