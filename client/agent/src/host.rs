//! 会话接本地或远端宿主：封装本地进程内服务与远端联机链路之间的统一转发。

use crate::remote::RemoteLink;
use crate::remote_args::RemoteArgs;
use mw_items::{ItemRegistry, PlayerInv};
use mw_net::PredictionId;
use mw_net_glue::Headless;
use mw_play::{FrameOutput, LockWindow, QuickReply, RemoteCmd, VoxelGame};
use mw_playtest::AgentProfile;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord};
use std::path::Path;
use std::time::{Duration, Instant};

const USE: u8 = 5;
/// 走时间的一帧至少占的墙钟时间（16 ms）。
pub const FRAME: Duration = Duration::from_millis(16);

enum Link {
    Local(Headless),
    Remote(RemoteLink),
}

/// 接着的服务（进程内本地宿主或远端联机服）。
pub(crate) struct Host {
    link: Link,
    opening: Option<BlockPos>,
    pub(crate) played_ms: u64,
    last: Instant,
    cheats: bool,
}

impl Host {
    pub(crate) fn open(
        dir: &Path,
        cfg: StreamConfig,
        profile: AgentProfile,
    ) -> Result<(Self, VoxelGame), String> {
        let cheats = crate::profile::cheats_enabled(profile);
        let (net, game) = Headless::open(dir, cfg, cheats)?;
        let host = Self {
            link: Link::Local(net),
            opening: None,
            played_ms: 0,
            last: Instant::now(),
            cheats,
        };
        Ok((host, game))
    }

    pub(crate) fn open_remote(
        args: &RemoteArgs,
        cfg: StreamConfig,
    ) -> Result<(Self, VoxelGame), String> {
        let (remote, game) = RemoteLink::open(args, cfg)?;
        let host = Self {
            link: Link::Remote(remote),
            opening: None,
            played_ms: 0,
            last: Instant::now(),
            cheats: false,
        };
        Ok((host, game))
    }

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

    pub(crate) const fn is_remote(&self) -> bool {
        matches!(self.link, Link::Remote(_))
    }

    pub(crate) const fn remote(&self) -> Option<&RemoteLink> {
        match &self.link {
            Link::Remote(r) => Some(r),
            Link::Local(_) => None,
        }
    }

    pub(crate) fn remote_mut(&mut self) -> Option<&mut RemoteLink> {
        match &mut self.link {
            Link::Remote(r) => Some(r),
            Link::Local(_) => None,
        }
    }

    pub(crate) fn is_disconnected(&self) -> bool {
        match &self.link {
            Link::Remote(r) => r.is_disconnected(),
            Link::Local(l) => l.lost.is_some(),
        }
    }

    pub(crate) fn inventories(&self) -> u64 {
        match &self.link {
            Link::Local(l) => l.inventories,
            Link::Remote(r) => r.inventories,
        }
    }

    pub(crate) fn receive(
        &mut self,
        game: &mut VoxelGame,
        items: &ItemRegistry,
        inv: &mut PlayerInv,
    ) {
        match &mut self.link {
            Link::Local(l) => l.receive(game, items, inv),
            Link::Remote(r) => r.receive(game, items, inv),
        }
    }

    pub(crate) fn after(
        &mut self,
        game: &mut VoxelGame,
        out: &FrameOutput,
        dt: f32,
    ) -> Result<(), String> {
        let res = match &mut self.link {
            Link::Remote(r) => r.after(game, out, dt),
            Link::Local(net) => Self::after_local(&mut self.opening, net, game, out, dt),
        };
        if dt > 0.0 {
            self.played_ms += (f64::from(dt) * 1000.0).round() as u64;
            std::thread::sleep(FRAME.saturating_sub(self.last.elapsed()));
            self.last = Instant::now();
        }
        res
    }

    fn after_local(
        opening: &mut Option<BlockPos>,
        net: &mut Headless,
        game: &mut VoxelGame,
        out: &FrameOutput,
        dt: f32,
    ) -> Result<(), String> {
        if let Some(at) = out.chest.or(out.furnace) {
            net.query_chest([at.x, at.y, at.z]);
        }
        if let Some(at) = out.opened {
            // 砂床的回话走砂床内容，不会有机器内容，不能挂着等。
            *opening = (!game.is_casting_bed(at)).then_some(at);
            net.query_machine([at.x, at.y, at.z]);
        }
        if let Some((pos, data)) = net.chest.take() {
            let at = BlockPos::new(pos[0], pos[1], pos[2]);
            if game.is_furnace_block(at) {
                game.install_remote_furnace(at, &data)?;
            } else {
                let (_, data) = LockWindow::window(&data)?;
                game.install_remote_chest(at, data)?;
            }
        }
        if let Some(at) = *opening {
            let pos = [at.x, at.y, at.z];
            if let Some((_, data)) = net.machine.take_if(|(p, _)| *p == pos) {
                *opening = None;
                match game.remote_quick(at, data.as_deref()) {
                    QuickReply::Done { cmds, .. } => {
                        for c in cmds {
                            net.factory(pos, c.kind, &c.item, c.count);
                        }
                    }
                    QuickReply::Open if data.is_none() => {
                        net.factory(pos, USE, "use", 1);
                    }
                    QuickReply::Open => {}
                }
            }
        }
        net.send(game, dt);
        if dt > 0.0 {
            net.tick()?;
        }
        net.lost.clone().map_or(Ok(()), Err)
    }

    pub(crate) fn tick(&self) -> Result<(), String> {
        match &self.link {
            Link::Local(l) => l.tick(),
            Link::Remote(_) => Ok(()),
        }
    }

    pub(crate) fn save(&self, dir: &Path) -> Result<(), String> {
        match &self.link {
            Link::Local(l) => l.save(dir),
            Link::Remote(_) => Err("远端联机模式由服务端负责存档".to_owned()),
        }
    }

    pub(crate) fn settled(&self) -> bool {
        match &self.link {
            Link::Local(l) => self.opening.is_none() && l.pending.is_empty() && l.chest_wait == 0,
            Link::Remote(r) => r.settled(),
        }
    }

    pub(crate) fn server_command(&self, line: String) {
        match &self.link {
            Link::Local(l) => l.server_command(line),
            Link::Remote(r) => r.server_command(line),
        }
    }

    pub(crate) fn clear_replies(&mut self) {
        match &mut self.link {
            Link::Local(l) => l.replies.clear(),
            Link::Remote(r) => r.replies.clear(),
        }
    }

    pub(crate) fn pop_reply(&mut self) -> Option<(bool, String)> {
        match &mut self.link {
            Link::Local(l) => l.replies.pop(),
            Link::Remote(r) => r.replies.pop(),
        }
    }

    pub(crate) fn has_reply(&self) -> bool {
        match &self.link {
            Link::Local(l) => !l.replies.is_empty(),
            Link::Remote(r) => !r.replies.is_empty(),
        }
    }

    pub(crate) fn command(&mut self, cmd: RemoteCmd) -> Option<PredictionId> {
        match &mut self.link {
            Link::Local(l) => l.command(cmd),
            Link::Remote(r) => r.command(cmd),
        }
    }

    pub(crate) fn has_outcome(&self, key: &PredictionId) -> bool {
        match &self.link {
            Link::Local(l) => l.outcomes.contains_key(key),
            Link::Remote(r) => r.outcomes.contains_key(key),
        }
    }

    pub(crate) fn remove_outcome(&mut self, key: &PredictionId) -> Option<Result<(), String>> {
        match &mut self.link {
            Link::Local(l) => l.outcomes.remove(key),
            Link::Remote(r) => r.outcomes.remove(key),
        }
    }

    pub(crate) fn query_chest(&mut self, pos: [Coord; 3]) {
        match &mut self.link {
            Link::Local(l) => l.query_chest(pos),
            Link::Remote(r) => r.query_chest(pos),
        }
    }

    pub(crate) fn query_machine(&mut self, pos: [Coord; 3]) {
        match &mut self.link {
            Link::Local(l) => l.query_machine(pos),
            Link::Remote(r) => r.query_machine(pos),
        }
    }

    pub(crate) fn has_machine(&self, pos: [Coord; 3]) -> bool {
        match &self.link {
            Link::Local(l) => l.machine.as_ref().is_some_and(|(p, _)| *p == pos),
            Link::Remote(r) => r.machine.as_ref().is_some_and(|(p, _)| *p == pos),
        }
    }

    pub(crate) fn take_machine(&mut self) -> Option<([Coord; 3], Option<Vec<u8>>)> {
        match &mut self.link {
            Link::Local(l) => l.machine.take(),
            Link::Remote(r) => r.machine.take(),
        }
    }
}
