//! 会话与宿主之间的等待、同步、命令回执及联机生命周期方法。

use crate::host::Host;
use crate::remote_args::ClockMode;
use crate::session::{OpenOptions, Session};
use mw_items::PlayerInv;
use mw_local_host::NewWorldSpec;
use mw_net_glue::window_cmd;
use mw_play::{Action, LockWindow, MachineWindow, PipeWindow, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::path::PathBuf;
use std::time::Duration;

const TRAILING: u32 = 6;
const PATIENCE: u32 = 2000;

type BackendParts = (
    Host,
    VoxelGame,
    PathBuf,
    Option<PathBuf>,
    Option<&'static mw_trials::Trial>,
    ClockMode,
);

impl Session {
    pub(crate) fn open_backend(
        opts: &OpenOptions,
        cfg: StreamConfig,
    ) -> Result<BackendParts, String> {
        if let Some(remote) = &opts.remote {
            if opts.clock_mode == ClockMode::ThinkPause {
                return Err("联机模式强制使用 realtime 时钟，禁止 think_pause".to_owned());
            }
            if opts.creative
                || opts.seed.is_some()
                || opts.trial.is_some()
                || opts.flat
                || opts.packs != crate::args::PackMode::Default
                || opts.dir.is_some()
            {
                return Err("远端联机模式使用服务端世界，禁止同时指定本地建图参数".to_owned());
            }
            let (host, game) = Host::open_remote(remote, cfg)?;
            return Ok((host, game, PathBuf::new(), None, None, ClockMode::Realtime));
        }
        let seq = Self::next_temp_seq();
        let (save_dir, temp_dir) = Host::prepare_save_dir(opts.dir.as_deref(), seq)?;
        let seed = opts.seed.unwrap_or(1);
        let mut trial_meta = None;
        if let Some(id) = &opts.trial {
            let t = mw_trials::find(id).ok_or_else(|| format!("没有试玩场景：{id}"))?;
            mw_trials::build(id, &save_dir)?;
            trial_meta = Some(t);
        }
        if !save_dir.join("world.txt").exists() {
            let mut spec = match opts.packs {
                crate::args::PackMode::Naval => NewWorldSpec::naval(seed),
                crate::args::PackMode::Sandbox => NewWorldSpec {
                    packs: Some(Vec::new()),
                    ..NewWorldSpec::new(seed)
                },
                crate::args::PackMode::Default => NewWorldSpec::new(seed),
            };
            if opts.flat {
                spec.preset = mw_worldgen::FLAT_PRESET.to_owned();
            }
            mw_local_host::create(&save_dir, &spec)?;
        }
        let (host, game) = Host::open(&save_dir, cfg, opts.profile)?;
        Ok((host, game, save_dir, temp_dir, trial_meta, opts.clock_mode))
    }

    /// 游戏时间，毫秒。单机按走过的帧算，联机按 `realtime` 墙钟计算。
    pub fn clock_ms(&self) -> u64 {
        match self.host.remote() {
            Some(r) => r.clock_ms(),
            None => self.host.played_ms,
        }
    }

    /// 联机空闲轮询：在等待下一条代理命令期间持续接收服务端事件与玩家位姿。
    pub fn pump_remote(&mut self) {
        if self.is_remote() && !self.host.is_disconnected() {
            let out = self.raw_frame(&FrameInput::default(), 0.0);
            self.record_output(&out);
            self.last_out = Some(out);
        }
    }

    /// 主动优雅断开远端联机会话（单机模式返回错误）。
    pub fn disconnect_remote(&mut self) -> Result<(), String> {
        let Some(remote) = self.host.remote_mut() else {
            return Err("仅远端联机模式支持 agent.disconnect".to_owned());
        };
        remote.disconnect();
        Ok(())
    }

    /// 在远端联机模式下重新接入原服务端并等待地面区块就绪。
    pub fn reconnect_remote(&mut self) -> Result<(), String> {
        let Some(remote) = self.host.remote_mut() else {
            return Err("仅远端联机模式支持 agent.reconnect".to_owned());
        };
        let game = remote.reconnect()?;
        let (items, recipes) = game.shared_catalog();
        self.game = game;
        self.items = items;
        self.recipes = recipes;
        self.inv = PlayerInv::new();
        self.inv.sync(&self.items);
        self.window = None;
        self.last_out = None;
        self.await_ground();
        if self.host.is_disconnected() || !self.game.remote_ready() {
            return Err("重连失败：会话断开或未能在超时内完成区块同步".to_owned());
        }
        self.sync();
        Ok(())
    }

    /// 切换世界（仅单机本地宿主模式可用）。
    pub fn replace_world(&mut self, opts: &OpenOptions) -> Result<(), String> {
        if self.is_remote() {
            return Err("远端联机模式下禁止切换本地世界".to_owned());
        }
        let _ = self.save();
        let replay = self.replay.take();
        let next = Self::open(opts)?;
        *self = next;
        if replay.is_some() {
            self.replay = replay;
        }
        Ok(())
    }

    /// 进场后让服务端把模式、物品和场景布置好。
    pub(crate) fn enter_host(
        &mut self,
        opts: &OpenOptions,
        trial: Option<&mw_trials::Trial>,
    ) -> Result<(), String> {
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
        self.host.request_mainline();
        self.sync();
        Ok(())
    }

    pub(crate) fn await_host(&mut self, mut done: impl FnMut(&Session) -> bool) -> bool {
        for _ in 0..PATIENCE {
            if done(self) {
                return true;
            }
            if self.is_remote() && self.host.is_disconnected() {
                return false;
            }
            let out = self.raw_frame(&FrameInput::default(), 0.0);
            self.record_output(&out);
            self.last_out = Some(out);
            if let Err(e) = self.host.tick() {
                self.note(e);
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }

    pub(crate) fn sync(&mut self) {
        let mut extra = 0;
        if !self.await_host(|s| {
            extra += u32::from(s.host.settled());
            extra > TRAILING
        }) {
            self.note("服务端的回话一直没到".to_owned());
        }
    }

    pub(crate) fn note(&mut self, text: String) {
        let t_ms = self.clock_ms();
        self.events.push(t_ms, "notice", text);
    }

    pub(crate) fn server_line(&mut self, line: &str) -> Result<String, String> {
        self.host.clear_replies();
        self.host.server_command(line.to_owned());
        self.await_host(|s| s.host.has_reply());
        match self.host.pop_reply() {
            Some((true, said)) => Ok(said),
            Some((false, said)) => Err(said),
            None => Err(format!("指令没有回执：{line}")),
        }
    }

    pub(crate) fn server_action(&mut self, action: Action) -> Result<(), String> {
        let cmd = window_cmd(action.clone(), self.game.throw_aim())
            .ok_or_else(|| format!("宿主里发不出这个操作：{action:?}"))?;
        self.sync();
        let seen = self.host.inventories();
        let key = self.host.command(cmd).ok_or("会话已经断开")?;
        self.await_host(|s| s.host.has_outcome(&key));
        let outcome = self.host.remove_outcome(&key);
        let mut frames = 0;
        self.await_host(|s| {
            frames += 1;
            frames > 12 || s.host.inventories() != seen
        });
        outcome.unwrap_or_else(|| Err("操作没有回执".into()))
    }

    pub(crate) fn refresh_box(&mut self, at: BlockPos) {
        self.host.query_chest([at.x, at.y, at.z]);
        self.sync();
    }

    pub(crate) fn server_machine(&mut self, at: BlockPos) -> Option<MachineWindow> {
        self.sync();
        let pos = [at.x, at.y, at.z];
        self.host.query_machine(pos);
        self.await_host(|s| s.host.has_machine(pos));
        let (_, data) = self.host.take_machine()?;
        let data = data?;
        let (_, data) = LockWindow::window(&data).ok()?;
        let inner = PipeWindow::split_covers(data).map_or(data, |(_, d)| d);
        MachineWindow::decode(inner).ok()
    }
}
