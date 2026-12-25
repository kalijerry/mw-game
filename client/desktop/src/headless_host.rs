//! 无画面的本地宿主：开发工具开一个临时单人世界，走和游戏里一样的联机路径收发。
//!
//! 只做工具要的最小一段：收区块和出生点、上报自己站在哪、报已装好的区块。
//! 界面、背包、生物和存档提示在 `voxel_app`，这里一概不碰。

use mw_local_host::{HostConfig, LocalHost};
use mw_net::{NetSession, PlayerPose, RemoteChunkSource, SessionEvent};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// 多久向服务端报一次已装好的区块。
const SYNC: Duration = Duration::from_millis(250);

/// 一个临时世界。字段按此顺序析构：先断会话，再停宿主，最后删目录。
pub(crate) struct HeadlessWorld {
    session: NetSession,
    pub(crate) game: VoxelGame,
    _host: LocalHost,
    synced: Instant,
    _dir: TempDir,
}

pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    /// 系统临时目录下一个本进程独有的空位置，目录由建世界时创建。
    pub(crate) fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("mw-headless-{}-{n}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 本程序编进去的玩法包，单机服务端按这份装配。
pub(crate) fn local_packs() -> Result<Vec<String>, String> {
    let plan = mw_play::resolve_pack_plan(&mw_play::PackConfig::default())?;
    Ok(plan.ordered.iter().map(|m| m.id.to_owned()).collect())
}

/// 打开本地世界的宿主配置。
pub(crate) fn host_config(dir: std::path::PathBuf) -> Result<HostConfig, String> {
    let mut config = HostConfig::new(dir);
    config.packs = Some(local_packs()?);
    Ok(config)
}

impl HeadlessWorld {
    /// 按种子建一个新世界并连上。
    pub(crate) fn create(models: &Models, seed: i64, view: StreamConfig) -> Result<Self, String> {
        let dir = TempDir::new();
        let spec = mw_local_host::NewWorldSpec {
            packs: Some(local_packs()?),
            ..mw_local_host::NewWorldSpec::new(seed)
        };
        mw_local_host::create(&dir.0, &spec)?;
        let host = LocalHost::open(host_config(dir.0.clone())?)?;
        let packs = mw_play::pack_config_from_requirements(host.requirements())?;
        let (source, wanted) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(models, source.clone(), glam::Vec3::ZERO, view, packs)?;
        let session =
            NetSession::connect_local(host.owner_config(), game.registry_arc(), source, wanted);
        Ok(Self {
            session,
            game,
            _host: host,
            synced: Instant::now(),
            _dir: dir,
        })
    }

    /// 走一帧：收服务端的东西，推进画面这边，再把自己的位置报回去。返回这一帧出的区块网格数。
    pub(crate) fn frame(&mut self, input: &FrameInput, dt: f32) -> usize {
        for event in self.session.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => self.game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    self.game.apply_remote_chunk(pos, chunk)
                }
                SessionEvent::ChunkRevoked { pos } => self.game.revoke_remote_scene(pos),
                _ => {}
            }
        }
        let meshes = self.game.frame(input, dt).meshes.len();
        let player = self.game.player();
        self.session
            .set_pose(self.game.remote_ready().then(|| PlayerPose {
                feet: player.body.pos.to_array(),
                yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
                crouching: player.body.crouching,
                prone: player.body.prone,
                swinging: false,
                ..Default::default()
            }));
        if self.synced.elapsed() >= SYNC {
            self.synced = Instant::now();
            self.session.set_loaded_chunks(self.game.loaded_chunks());
        }
        meshes
    }
}
