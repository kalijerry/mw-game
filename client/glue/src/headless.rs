//! 不开窗口接进程内服务：按桌面端的收发方式接会话，世界由调用方一拍一拍地推进。
//! 对照测试和自动代玩共用。窗口、背包界面和提示归调用方。

use crate::{apply_world, edit_cmd, Applied};
use mw_items::{ItemRegistry, PlayerInv};
use mw_net::{
    Aboard, CommandFailure, LiftDir, NetSession, PlayerPose, PredictionId, SessionEvent,
    SessionState,
};
use mw_network::authority::AuthorityService;
use mw_play::{DamageSource, RemoteCmd, Tell, VoxelGame};
use mw_world::{BlockPos, Coord};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

mod open;
mod query;
mod send;
mod vault;
mod view;
pub use open::CustomPacks;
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
    /// 收到的容器查询回话队列（含空容器的 `None`），供合成器扳手/蓝图走查使用。
    pub chest_replies: Vec<([Coord; 3], Option<Vec<u8>>)>,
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
    /// 位置被服务端拉回过几次（走得太快、穿过方块等）。
    pub corrections: u64,
    /// 最近一次收到的本人路标。
    pub waypoints: Option<Vec<u8>>,
    /// 最近一次库网终端查询的回话，取走为止。
    pub vault: Option<VaultReply>,
    /// 服务端说给本人听的话，按到达顺序。
    pub told: Vec<String>,
    /// 斜杠指令的回执，按到达顺序：成败和原文。
    pub replies: Vec<(bool, String)>,
    /// 还没回话的容器查询数（按格子算）。
    pub chest_wait: u32,
    /// 问过、还没回话的格子。
    chest_asked: Vec<[Coord; 3]>,
    /// 服务端背包；还有命令在途时先不装，免得盖掉预测。
    inventory: Option<Vec<u8>>,
    /// 权威服务每拍推进的游戏时间（毫秒），供可选虚拟时钟同步递增。
    virtual_tick_ms: u64,
}

impl Headless {
    /// 收下服务端发来的东西，装进游戏和背包。一帧之前调用。
    pub fn receive(&mut self, game: &mut VoxelGame, items: &ItemRegistry, inv: &mut PlayerInv) {
        for event in self.session.poll_events() {
            if let SessionEvent::Presence {
                correction: Some(_),
                ..
            } = &event
            {
                self.corrections += 1;
            }
            // 只改世界的事件走桌面端同一份处理。
            let Applied::Left(event) = apply_world(game, &self.session, event, None) else {
                continue;
            };
            match event {
                SessionEvent::ChestContents { pos, data, .. } => {
                    self.chest_answered(pos);
                    self.chest_replies.push((pos, data.clone()));
                    self.chest = data.map(|data| (pos, data));
                }
                SessionEvent::ChestQueryFailed { pos, .. } => {
                    game.remote_quick_failed(BlockPos::new(pos[0], pos[1], pos[2]));
                    self.chest_answered(pos);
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
        self.send_frame(game, dt, true);
    }

    /// 与 [`Self::send`] 相同，允许调用方按桌面节奏单独控制完整区块清单的上报。
    pub fn send_frame(&mut self, game: &mut VoxelGame, dt: f32, sync_loaded: bool) {
        if !game.remote_ready() {
            return;
        }
        let player = game.player();
        self.session.set_pose(Some(PlayerPose {
            feet: player.body.pos.to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            crouching: player.body.crouching,
            prone: player.body.prone,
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
        if sync_loaded {
            self.session.set_loaded_chunks(game.loaded_chunks());
        }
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
        for pos in game.take_remote_chest_queries() {
            self.session.query_chest(pos);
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

    /// 开关本无头会话的确定性虚拟游戏时钟（默认关闭）。
    pub fn set_virtual_clock(&mut self, enabled: bool) {
        self.session.set_virtual_clock(enabled);
    }

    /// 开启本无头会话的确定性虚拟游戏时钟。
    pub fn enable_virtual_clock(&mut self) {
        self.session.set_virtual_clock(true);
    }

    /// 本无头会话是否启用了确定性虚拟游戏时钟。
    pub fn virtual_clock_enabled(&self) -> bool {
        self.session.virtual_clock_enabled()
    }

    /// 当前确定性虚拟游戏时钟的毫秒数；未启用时返回 `None`。
    pub fn virtual_clock_ms(&self) -> Option<u64> {
        self.session.virtual_clock_ms()
    }

    /// 服务端世界走一拍；启用虚拟时钟时先同步冲刷未确认路径，再按 `tick_ms` 推进游戏时钟。
    pub fn tick(&self) -> Result<(), String> {
        if self.session.virtual_clock_enabled() {
            self.session.flush_presence();
        }
        self.auth.tick().map_err(|e| format!("{e:#}"))?;
        if self.session.virtual_clock_enabled() {
            self.session.advance_virtual_clock(self.virtual_tick_ms);
            self.sync_views();
        }
        Ok(())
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
