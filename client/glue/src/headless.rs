//! 不开窗口接进程内服务：按桌面端的收发方式接会话，世界由调用方一拍一拍地推进。
//! 对照测试和自动代玩共用。窗口、背包界面和提示归调用方。

use crate::{apply_world, edit_cmd, Applied};
use glam::Vec3;
use mw_items::{ItemRegistry, PlayerInv};
use mw_net::{
    Aboard, CommandFailure, LiftDir, LocalConfig, NetSession, PlayerPose, PredictionId,
    RemoteChunkSource, SessionEvent, SessionState,
};
use mw_network::authority::{AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_play::{DamageSource, RemoteCmd, Tell, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

mod query;
mod send;
mod vault;
mod view;
pub use vault::VaultReply;

/// 本机玩家的票据。服务只在进程内，不对外。
const TICKET: [u8; 32] = [7; 32];
/// 失败机器查询记录上限，防止长跑中无界增长。
const MAX_MACHINE_FAILED: usize = 64;

/// 一条命令的结论：没执行成时带原因。
pub type Outcome = Result<(), String>;

/// 一次死亡：死因和遗物箱位置。
pub type Died = (DamageSource, Option<BlockPos>);

/// 进程内服务和接着它的会话。
pub struct Headless {
    pub(crate) auth: Arc<AuthorityService>,
    session: NetSession,
    /// 已发出、还没有结论的命令，以及结论要怎么收尾。
    pub pending: BTreeMap<PredictionId, Tell>,
    /// 最近一次容器查询的回话，装进本机后取走。
    pub chest: Option<([Coord; 3], Vec<u8>)>,
    /// 最近一次机器查询的回话；里层 `None` 表示那里不是机器。
    pub machine: Option<([Coord; 3], Option<Vec<u8>>)>,
    /// 同一次收取里被后一份顶掉的机器内容。
    pub replaced: Vec<([Coord; 3], Option<Vec<u8>>)>,
    /// 失败了的机器查询坐标（去重且有上限），成功回话、取走或重查同坐标时清掉。
    pub machine_failed: BTreeSet<[Coord; 3]>,
    /// 有结论的命令，取走为止。
    pub outcomes: BTreeMap<PredictionId, Outcome>,
    /// 还没处理的死亡。
    pub died: Option<Died>,
    /// 连接断了的原因。
    pub lost: Option<String>,
    /// 已经装进背包的服务端背包份数。
    pub inventories: u64,
    /// 收到过几次砂床内容。
    pub beds: u64,
    /// 最近一次收到的本人路标。
    pub waypoints: Option<Vec<u8>>,
    /// 最近一次库网终端查询的回话，取走为止。
    pub vault: Option<VaultReply>,
    /// 服务端说给本人听的话，按到达顺序。
    pub told: Vec<String>,
    /// 斜杠指令的回执，按到达顺序：成败和原文。
    pub replies: Vec<(bool, String)>,
    /// 还没回话的容器查询数。
    pub chest_wait: u32,
    /// 服务端背包；还有命令在途时先不装，免得盖掉预测。
    inventory: Option<Vec<u8>>,
}

impl Headless {
    /// 用进程内服务打开 `dir` 里已经建好的世界，返回画面这边的游戏。
    /// `cheats` 决定能不能用作弊指令。
    pub fn open(dir: &Path, view: StreamConfig, cheats: bool) -> Result<(Self, VoxelGame), String> {
        Self::open_with(&Models::default(), dir, view, cheats)
    }

    /// 同 [`Self::open`]，画面按 `models` 装配；要出图的调用方用。
    pub fn open_with(
        models: &Models,
        dir: &Path,
        view: StreamConfig,
        cheats: bool,
    ) -> Result<(Self, VoxelGame), String> {
        let meta = mw_save::read_world_meta(dir).map_err(|e| e.to_string())?;
        let floor = meta.spawn.ok_or("world has no spawn point")?;
        let [x, y, z] = floor.map(|v| v as Coord);
        let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y + dy, z).chunk());
        let grants =
            AuthorityGrants::for_owner(&TICKET, "me", near.into()).map_err(|e| format!("{e:#}"))?;
        view::set_host(&grants, cheats, &view);
        let auth = AuthorityService::open(AuthorityConfig::from_saved(dir, grants))
            .map_err(|e| format!("{e:#}"))?;
        let packs = auth.requirements().clone();
        let (source, wanted) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            models,
            source.clone(),
            Vec3::ZERO,
            view,
            mw_play::pack_config_from_requirements(&packs)?,
        )?;
        let config = LocalConfig {
            service: auth.clone(),
            ticket: TICKET,
            expected_packs: packs,
        };
        let session = NetSession::connect_local(config, game.registry_arc(), source, wanted);
        let headless = Self {
            auth,
            session,
            pending: BTreeMap::new(),
            chest: None,
            machine: None,
            replaced: Vec::new(),
            machine_failed: BTreeSet::new(),
            outcomes: BTreeMap::new(),
            died: None,
            lost: None,
            inventory: None,
            inventories: 0,
            beds: 0,
            vault: None,
            told: Vec::new(),
            replies: Vec::new(),
            waypoints: None,
            chest_wait: 0,
        };
        Ok((headless, game))
    }

    /// 收下服务端发来的东西，装进游戏和背包。一帧之前调用。
    pub fn receive(&mut self, game: &mut VoxelGame, items: &ItemRegistry, inv: &mut PlayerInv) {
        for event in self.session.poll_events() {
            // 只改世界的事件走桌面端同一份处理。
            let Applied::Left(event) = apply_world(game, &self.session, event, None) else {
                continue;
            };
            match event {
                SessionEvent::ChestContents { pos, data, .. } => {
                    self.chest_wait = self.chest_wait.saturating_sub(1);
                    self.chest = data.map(|data| (pos, data));
                }
                SessionEvent::ChestQueryFailed { .. } => {
                    self.chest_wait = self.chest_wait.saturating_sub(1);
                }
                SessionEvent::MachineContents { pos, data, .. } => {
                    self.machine_failed.remove(&pos);
                    let bytes = data.as_deref().unwrap_or_default();
                    if game.apply_remote_casting(pos, bytes) {
                        self.beds += 1;
                    } else {
                        self.replaced.extend(self.machine.replace((pos, data)));
                    }
                }
                SessionEvent::MachineQueryFailed { pos, .. } => {
                    game.remote_quick_failed(BlockPos::new(pos[0], pos[1], pos[2]));
                    if self.machine_failed.len() >= MAX_MACHINE_FAILED
                        && !self.machine_failed.contains(&pos)
                    {
                        self.machine_failed.pop_first();
                    }
                    self.machine_failed.insert(pos);
                }
                SessionEvent::VaultContents { view, .. } => self.vault = Some(Ok(view)),
                SessionEvent::VaultQueryFailed { error, .. } => self.vault = Some(Err(error)),
                SessionEvent::ChatMessage { text, .. } => self.told.push(text),
                SessionEvent::Inventory { data, .. } => self.inventory = Some(data),
                SessionEvent::Waypoints(book) => self.waypoints = Some(book),
                // 和桌面端一样收尾预测：确认后等下一份区块，没执行就撤掉。
                SessionEvent::CommandAck { prediction, .. } => {
                    if self.pending.remove(&prediction) == Some(Tell::Respawn) {
                        game.remote_respawned();
                    }
                    game.await_remote_snapshot(prediction.0);
                    self.outcomes.insert(prediction, Ok(()));
                }
                SessionEvent::CommandErr {
                    prediction,
                    failure,
                    error,
                    ..
                } => {
                    if let Some(tell) = self.pending.remove(&prediction) {
                        game.remote_refused(tell);
                    }
                    match failure {
                        CommandFailure::Unknown => game.await_remote_snapshot(prediction.0),
                        _ => game.reject_remote_edit(prediction.0),
                    }
                    self.outcomes.insert(prediction, Err(error));
                }
                SessionEvent::Died { relic, cause, .. } => {
                    let death = game.remote_death(relic, cause);
                    self.died = Some((death.source, death.relic));
                }
                SessionEvent::StateChanged(SessionState::Disconnected { reason }) => {
                    self.lost = Some(reason);
                }
                SessionEvent::ServerCommandResult { ok, message, .. } => {
                    self.replies.push((ok, message));
                }
                _ => {}
            }
        }
        if self.pending.is_empty() {
            if let Some(data) = self.inventory.take() {
                match mw_play::decode_server_inventory(items, &data) {
                    Ok(next) => {
                        *inv = next;
                        game.adopt_server_selection(inv.selected);
                        self.inventories += 1;
                    }
                    Err(e) => self.lost = Some(e),
                }
            }
        }
    }

    /// 一帧之后：上报位姿，把这一帧的改动和操作发出去。
    pub fn send(&mut self, game: &mut VoxelGame, dt: f32) {
        if !game.remote_ready() {
            return;
        }
        let player = game.player();
        self.session.set_pose(Some(PlayerPose {
            feet: player.body.pos.to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            crouching: player.body.crouching,
            aboard: game.deck_pose().map(|d| Aboard {
                space: d.space,
                feet: d.feet,
                yaw: d.yaw.rem_euclid(std::f32::consts::TAU),
                pitch: d.pitch,
            }),
            // 和桌面端一样报升降台的跨层方向，服务端据此认可跨层位移。
            lift: game.lift_report().map(|up| match up {
                true => LiftDir::Up,
                false => LiftDir::Down,
            }),
            ..Default::default()
        }));
        self.session.set_loaded_chunks(game.loaded_chunks());
        // 和桌面端一样每帧交出手里已有的载具和按键，服务端才会回载具画面。
        self.session.ask_vehicles(game.vehicle_ask());
        self.session.steer(game.helm_ask());
        // 机器在不在转由服务端说了算，到时间问一次。
        if let Some(cells) = game.motion_ask(mw_net::MAX_MOTIONS) {
            self.session.ask_motions(cells);
        }
        // 同一帧里换格又挖放时，选格要排在前面，不然服务端还按上一格的东西算。
        if let Some(cmd) = game.remote_select_cmd() {
            self.command_seen(cmd, None);
        }
        let (session, pending) = (&self.session, &mut self.pending);
        game.send_remote_edits(|pos, block, click| {
            let pos = [pos.x, pos.y, pos.z];
            let key = session.send(edit_cmd(pos, block, click))?;
            pending.insert(key, Tell::Quiet);
            Some(key.0)
        });
        for pos in game.take_remote_queries() {
            self.machine_failed.remove(&pos);
            self.session.query_machine(pos);
        }
        let mut cmds: Vec<RemoteCmd> = game.remote_use_cmds();
        cmds.extend(game.remote_attack_cmd());
        cmds.extend(game.remote_pickups((dt * 1000.) as u32));
        for cmd in cmds {
            let target = game.seen_target(&cmd);
            self.command_seen(cmd, target);
        }
        crate::note_edits(game, &self.session);
    }

    /// 服务端世界走一拍。
    pub fn tick(&self) -> Result<(), String> {
        self.auth.tick().map_err(|e| format!("{e:#}"))
    }

    /// 写盘，返回时已经落盘。
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        self.auth
            .save_at_boundary(dir)
            .map_err(|e| format!("{e:#}"))
    }
}

impl Drop for Headless {
    fn drop(&mut self) {
        self.auth.close();
    }
}
