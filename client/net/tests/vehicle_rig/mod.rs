//! 载具联机测试的场地：一辆车、两个客户端和按墙钟推进的服务端。
mod eyes;
mod open;
mod terrain;
mod trunk;

use glam::Vec3;
use mw_items::{ItemRegistry, PlayerInv};
use mw_net::{
    Aboard, NetSession, PlayerPose, RemoteChunkSource, RemoteConfig, SessionCmd, SessionEvent,
    VisiblePlayer,
};
use mw_network::authority::AuthorityService;
use mw_play::{Mode, PackConfig, RemoteActor, RemoteCmd, SpaceBlockCue, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_scene::voxel::models::Models;
use mw_world::BlockPos;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use open::MOUNT;
#[allow(unused_imports)]
pub use terrain::{chunks, terrain, CORE, FLOOR, TRACK};
pub use trunk::{trunk_bytes, MILL, TRUNK};

pub struct Client {
    pub game: VoxelGame,
    pub session: NetSession,
    pub others: Vec<VisiblePlayer>,
    pub corrected: u32,
    /// 手里的东西。为空时用固定的快捷栏。
    pub bag: Option<(PlayerInv, ItemRegistry)>,
    pub ready: bool,
    /// 服务端说的小船、矿车和坐骑：编号和位置。
    pub boats: Vec<(u64, Vec3)>,
    /// 上一帧走了多少秒。
    pub dt: f32,
    /// 服务端对按键的回答，最近一份。
    pub tells: String,
    /// 服务端背包的修订号，场景里最近的掉落物。
    pub inventory: u64,
    pub drop: Option<u64>,
    pub command: Option<(bool, String)>,
    /// 最新权威舰炮快照，和曾实际看到过在飞的弹号。
    pub guns: mw_network::authority::GunFrame,
    pub shots: std::collections::BTreeSet<u64>,
    /// 最近一次右键打开的箱子。
    pub opened: Option<BlockPos>,
    /// 右键的机器，服务端已经答话。这里的服务端不带工厂，内容在服务端自己的测试里核对。
    pub machine: Option<BlockPos>,
    /// 车上挖放的音效提示，按先后。
    #[allow(dead_code)]
    pub cues: Vec<SpaceBlockCue>,
}

impl Client {
    pub fn join(cfg: RemoteConfig) -> Self {
        let (source, requests) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            &Models::default(),
            source.clone(),
            Vec3::ZERO,
            Default::default(),
            PackConfig::default(),
        )
        .unwrap();
        let registry: Arc<_> = game.registry_arc();
        let session = NetSession::connect_with_source(cfg, registry, source, requests);
        session.set_loaded_chunks(chunks());
        Self {
            game,
            session,
            others: Vec::new(),
            corrected: 0,
            bag: None,
            ready: false,
            boats: Vec::new(),
            dt: 0.0,
            tells: String::new(),
            inventory: 0,
            command: None,
            guns: Default::default(),
            shots: Default::default(),
            drop: None,
            opened: None,
            machine: None,
            cues: Vec::new(),
        }
    }

    /// 和桌面端每帧做的一样：收事件、走一帧、交出位置和命令。
    pub fn frame(&mut self, input: &FrameInput, dt: f32) {
        self.dt = dt;
        let game = &mut self.game;
        for ev in self.session.poll_events() {
            match ev {
                SessionEvent::Spawn { feet } => game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated {
                    pos,
                    revision,
                    chunk,
                    drops,
                    ..
                } => {
                    self.drop = drops.first().map(|d| d.id).or(self.drop);
                    game.apply_remote_scene(pos, revision, chunk, []);
                }
                SessionEvent::Vehicles(frame) => {
                    let stirred = game.apply_remote_vehicles(&frame);
                    self.session.refresh_chunks(stirred);
                }
                SessionEvent::Wildlife(view) => {
                    self.boats = view
                        .actors
                        .iter()
                        .filter(|a| ["base:boat", "base:cart", MOUNT].contains(&&*a.kind))
                        .map(|a| (a.id, Vec3::from(a.pos_mm.map(|v| v as f32 / 1000.0))))
                        .collect();
                    let all = view.actors.into_iter().map(|a| RemoteActor {
                        id: a.id,
                        kind: a.kind,
                        pos_mm: a.pos_mm,
                        vel_mm_s: a.vel_mm_s,
                        yaw_mdeg: a.yaw_mdeg,
                        hurt_seq: a.hurt_seq,
                        down: a.down,
                    });
                    game.apply_remote_wildlife(view.serial, view.revision, view.env, all);
                }
                SessionEvent::Guns(frame) => {
                    self.shots.extend(frame.shells.iter().map(|s| s.id));
                    self.guns = frame.clone();
                    game.apply_guns(frame);
                }
                SessionEvent::Helm(tell) => {
                    self.tells = format!(
                        "{} {} {} {:.1}",
                        tell.upto, tell.step, tell.early, tell.pose.at[2]
                    );
                    game.apply_helm(&tell);
                }
                SessionEvent::Presence {
                    correction,
                    players,
                    ..
                } => {
                    self.others = players;
                    if let Some(c) = correction {
                        self.corrected += 1;
                        match c.pose.aboard {
                            Some(a) => {
                                game.correct_position(c.pose.feet, Some((a.space, a.feet)));
                            }
                            None => {
                                let feet = game.replay_walk(c.pose.feet, &c.after);
                                self.session.retrace(&feet);
                            }
                        }
                    }
                }
                SessionEvent::Inventory { revision, .. } => self.inventory = revision,
                SessionEvent::ChestContents { pos, data, .. } => {
                    let at = BlockPos::new(pos[0], pos[1], pos[2]);
                    let data = data.expect("箱子在");
                    game.install_remote_chest(at, &data).unwrap();
                }
                SessionEvent::MachineContents { pos, .. } => {
                    self.machine = Some(BlockPos::new(pos[0], pos[1], pos[2]));
                }
                SessionEvent::MachineQueryFailed { error, .. } => println!("机器打不开：{error}"),
                SessionEvent::ChestQueryFailed { error, .. } => println!("打不开：{error}"),
                SessionEvent::ServerCommandResult { ok, message, .. } => {
                    self.command = Some((ok, message));
                }
                SessionEvent::CommandErr { error, .. } => println!("被拒：{error}"),
                _ => {}
            }
        }
        let out = match &mut self.bag {
            Some((inv, items)) => {
                let mode = Mode::Survival;
                let mut hands = Survival { inv, items, mode };
                game.frame_with(input, dt, &mut hands)
            }
            None => game.frame(input, dt),
        };
        self.cues.extend(out.space_mining);
        for note in out.notices {
            println!("提示：{note}");
        }
        // 桌面端也是右键时要一次内容，到了再开窗。
        if let Some(at) = out.chest {
            self.opened = Some(at);
            self.session.query_chest([at.x, at.y, at.z]);
        }
        if let Some(at) = out.opened {
            self.session.query_machine([at.x, at.y, at.z]);
        }
        self.ready = game.remote_ready();
        for cmd in game.remote_use_cmds() {
            let cmd = match cmd {
                RemoteCmd::Vehicle { op, id, pos } => SessionCmd::Vehicle { op, id, pos },
                RemoteCmd::Gun(order) => SessionCmd::Gun(order),
                RemoteCmd::Boat { op, id, pos_mm } => SessionCmd::Boat { op, id, pos_mm },
                RemoteCmd::Deck(edit) => SessionCmd::Deck(edit),
                _ => continue,
            };
            self.session.send(cmd);
        }
        let player = game.player();
        let pose = self.ready.then(|| PlayerPose {
            feet: player.body.pos.to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            aboard: game.deck_pose().map(|d| Aboard {
                space: d.space,
                feet: d.feet,
                yaw: d.yaw,
                pitch: d.pitch,
            }),
            lift: None,
            crouching: player.body.crouching,
            prone: false,
            swinging: false,
            hand: Default::default(),
        });
        self.session.set_pose(pose);
        self.session.ask_vehicles(game.vehicle_ask());
        self.session.steer(game.helm_ask());
    }
}

pub struct Stage {
    pub bus: Arc<AuthorityService>,
    pub all: [Client; 2],
    pub last: Instant,
    pub due: Duration,
    /// 存档目录、运行时和代理，用完一起收走。
    #[allow(dead_code)]
    pub keep: Box<dyn std::any::Any>,
}

impl Stage {
    /// 按墙钟一起往前走，直到 `done`。第一个客户端用 `input`，第二个站着看。
    pub fn run(&mut self, what: &str, input: FrameInput, done: impl Fn(&[Client; 2]) -> bool) {
        let start = Instant::now();
        let mut input = input;
        while start.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(12));
            let dt = self.last.elapsed();
            self.last = Instant::now();
            self.due += dt;
            while self.due >= Duration::from_millis(50) {
                self.due -= Duration::from_millis(50);
                self.bus.tick().unwrap();
            }
            let [a, b] = &mut self.all;
            a.frame(&input, dt.as_secs_f32());
            b.frame(&FrameInput::default(), dt.as_secs_f32());
            // 右键只按一下。
            (input.use_pressed, input.use_held) = (false, false);
            if done(&self.all) {
                return;
            }
        }
        panic!("等不到：{what}");
    }

    pub fn wait(&mut self, input: FrameInput, seconds: f32) {
        let start = Instant::now();
        self.run("时间到", input, |_| {
            start.elapsed().as_secs_f32() > seconds
        });
    }
}

pub fn press(forward: f32, sneak: bool, click: bool) -> FrameInput {
    FrameInput {
        movement: MoveInput {
            forward,
            sneak,
            ..MoveInput::default()
        },
        use_pressed: click,
        use_held: click,
        ..FrameInput::default()
    }
}
