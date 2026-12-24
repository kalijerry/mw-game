//! 远端联机会话链路：复用 `mw-net` 与 `mw-net-glue` 连接 `mw-network host` 或 `live`。

mod events;

pub(crate) use events::{attach_meta, remote_tool_schemas};

use crate::remote_args::{read_ticket_file, resolve_addr, RemoteArgs};
use glam::Vec3;
use mw_net::{
    negotiate_server_packs, server_fingerprint, sign_in, Kind, NetSession, PackRequirements,
    PredictionId, RemoteChunkSource, RemoteConfig, Request, SessionCmd, SessionState, Trust,
    VisiblePlayer, ENGINE_VERSION,
};
use mw_net_glue::session_cmd;
use mw_play::{RemoteCmd, Tell, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;
use std::time::Instant;

const USE: u8 = 5;

/// 远端联机会话后端，按实时时钟运行。
pub(crate) struct RemoteLink {
    pub(super) session: Option<NetSession>,
    pub(super) cfg: RemoteConfig,
    stream_cfg: StreamConfig,
    pub(super) state: SessionState,
    pub(super) roster: Vec<String>,
    pub(super) peers: Vec<VisiblePlayer>,
    started_at: Instant,
    pub(super) last_loaded_sync: Instant,
    pub(super) last_disconnect_reason: Option<String>,
    pub(crate) pending: BTreeMap<PredictionId, Tell>,
    pub(crate) chest: Option<([Coord; 3], Vec<u8>)>,
    pub(crate) machine: Option<([Coord; 3], Option<Vec<u8>>)>,
    pub(crate) outcomes: BTreeMap<PredictionId, Result<(), String>>,
    pub(crate) lost: Option<String>,
    pub(crate) inventories: u64,
    pub(crate) replies: Vec<(bool, String)>,
    pub(crate) chest_wait: u32,
    pub(super) opening: Option<BlockPos>,
    pub(super) inventory: Option<Vec<u8>>,
}

impl RemoteLink {
    /// 登录或携带票据接入远端服务端，并完成玩法包协商与会话启动。
    pub(crate) fn open(
        args: &RemoteArgs,
        stream_cfg: StreamConfig,
    ) -> Result<(Self, VoxelGame), String> {
        let addr = resolve_addr(&args.connect)?;
        let mode = args.mode.to_net_mode();
        let pin = match &args.server_pin {
            Some(p) => p.trim().to_owned(),
            None => {
                server_fingerprint(addr, mode).map_err(|e| format!("读取服务端指纹失败：{e:?}"))?
            }
        };
        let ticket = match &args.ticket_file {
            Some(path) => read_ticket_file(path)?,
            None => {
                let name = args.user.as_deref().unwrap_or("").trim();
                let password = args.password.as_deref().unwrap_or("");
                let invite = args.invite.as_deref().unwrap_or("");
                let kind = if args.register {
                    Kind::Register
                } else {
                    Kind::Login
                };
                sign_in(
                    addr,
                    mode,
                    &pin,
                    &Request {
                        kind,
                        name,
                        password,
                        invite,
                    },
                )
                .map_err(|e| format!("账号认证失败：{e:?}"))?
            }
        };
        let mut cfg = RemoteConfig {
            addr,
            trust: Trust::Pinned(pin),
            ticket,
            mode,
            expected_packs: PackRequirements::empty(ENGINE_VERSION),
            appearance_pack: None,
        };
        cfg.expected_packs = negotiate_server_packs(&cfg, None)
            .map_err(|e| format!("协商玩法包失败：{e}"))?
            .1;
        let (session, game) = Self::connect_session(&cfg, stream_cfg.clone())?;
        let now = Instant::now();
        let link = Self {
            session: Some(session),
            cfg,
            stream_cfg,
            state: SessionState::Connecting,
            roster: Vec::new(),
            peers: Vec::new(),
            started_at: now,
            last_loaded_sync: now,
            last_disconnect_reason: None,
            pending: BTreeMap::new(),
            chest: None,
            machine: None,
            outcomes: BTreeMap::new(),
            lost: None,
            inventories: 0,
            replies: Vec::new(),
            chest_wait: 0,
            opening: None,
            inventory: None,
        };
        Ok((link, game))
    }

    fn connect_session(
        cfg: &RemoteConfig,
        stream_cfg: StreamConfig,
    ) -> Result<(NetSession, VoxelGame), String> {
        let (source, wanted) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            &Models::default(),
            source.clone(),
            Vec3::ZERO,
            stream_cfg,
            mw_play::pack_config_from_requirements(&cfg.expected_packs)?,
        )?;
        let session =
            NetSession::connect_with_source(cfg.clone(), game.registry_arc(), source, wanted);
        Ok((session, game))
    }

    pub(crate) fn clock_ms(&self) -> u64 {
        self.started_at.elapsed().as_millis().min(u64::MAX as u128) as u64
    }

    pub(crate) fn is_disconnected(&self) -> bool {
        self.session.is_none() || matches!(self.state, SessionState::Disconnected { .. })
    }

    pub(crate) fn state_name(&self) -> &'static str {
        if self.session.is_none() {
            return "disconnected";
        }
        match self.state {
            SessionState::Connecting => "connecting",
            SessionState::Connected { .. } => "connected",
            SessionState::Reconnecting { .. } => "reconnecting",
            SessionState::Disconnected { .. } => "disconnected",
        }
    }

    pub(crate) fn command(&mut self, cmd: RemoteCmd) -> Option<PredictionId> {
        let tell = cmd.tell();
        let key = self.session.as_ref()?.send_seen(session_cmd(cmd), None)?;
        self.pending.insert(key, tell);
        Some(key)
    }

    pub(super) fn factory(&mut self, pos: [Coord; 3], kind: u8, item: &str, count: u32) {
        if let Some(session) = self.session.as_ref() {
            if let Some(key) = session.send(SessionCmd::Factory {
                pos,
                kind,
                item: item.to_owned(),
                count,
                expect_rev: 0,
            }) {
                self.pending.insert(key, Tell::Use);
            }
        }
    }

    pub(crate) fn server_command(&self, line: String) {
        if let Some(session) = self.session.as_ref() {
            session.send_server_command(line);
        }
    }

    pub(crate) fn query_chest(&mut self, pos: [Coord; 3]) {
        self.chest = None;
        self.chest_wait += 1;
        if let Some(session) = self.session.as_ref() {
            session.query_chest(pos);
        }
    }

    pub(crate) fn query_machine(&mut self, pos: [Coord; 3]) {
        self.machine = None;
        if let Some(session) = self.session.as_ref() {
            session.query_machine(pos);
        }
    }

    pub(crate) fn settled(&self) -> bool {
        self.opening.is_none() && self.pending.is_empty() && self.chest_wait == 0
    }

    /// 主动优雅断开联机会话并通知服务端离场。
    pub(crate) fn disconnect(&mut self) {
        if let Some(session) = self.session.take() {
            session.close();
        }
        self.pending.clear();
        self.opening = None;
        self.peers.clear();
        self.roster.clear();
        self.last_disconnect_reason = Some("主动断开".to_owned());
        self.state = SessionState::Disconnected {
            reason: "主动断开".to_owned(),
        };
    }

    /// 重新连接远端服务端并返回全新的 `VoxelGame`。
    pub(crate) fn reconnect(&mut self) -> Result<VoxelGame, String> {
        if let Some(session) = self.session.take() {
            session.close();
        }
        let (session, game) = Self::connect_session(&self.cfg, self.stream_cfg.clone())?;
        self.session = Some(session);
        self.state = SessionState::Connecting;
        self.lost = None;
        self.last_disconnect_reason = None;
        self.pending.clear();
        self.chest = None;
        self.machine = None;
        self.outcomes.clear();
        self.inventory = None;
        self.opening = None;
        self.chest_wait = 0;
        self.peers.clear();
        self.roster.clear();
        self.last_loaded_sync = Instant::now();
        Ok(game)
    }
}

impl Drop for RemoteLink {
    fn drop(&mut self) {
        if let Some(session) = self.session.take() {
            session.close();
        }
    }
}
