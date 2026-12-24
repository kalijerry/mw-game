//! 联机局台架：清单、方块和时间都照服务端的样子喂给客户端。
use glam::Vec3;
use mw_forge_ring::pave;
use mw_motion::{Drive, Quat, Seat};
use mw_play::{PackConfig, RemoteDecks, VoxelGame};
use mw_player::FrameInput;
use mw_space_store::{Space, SpaceKey, Spaces, Wrap};
use mw_space_walk::{encode_ring, Ring};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const DT: f32 = 1.0 / 60.0;
pub const CENTER: Vec3 = Vec3::new(0.5, 400.0, 0.5);
/// 内甲板入口，环上格子坐标。
const ENTRANCE: [f32; 3] = [0.5, 0.0, 10.5];

struct Air;

impl ChunkSource for Air {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

/// 联机局和它收到的那份清单。服务端时间按帧走，和本机快慢无关。
pub struct Online {
    pub game: VoxelGame,
    pub key: SpaceKey,
    note: Vec<u8>,
    pub listed: bool,
    base: Instant,
    now_ms: u64,
    frames: u64,
}

impl Online {
    pub fn open() -> Self {
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut game = VoxelGame::open_remote(
            &Default::default(),
            Arc::new(Air),
            Vec3::ZERO,
            cfg,
            PackConfig::default(),
        )
        .unwrap();
        game.apply_remote_spawn([0.5, 464.0, 0.5]);
        let at = BlockPos::new(0, 464, 0).chunk();
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    let pos = ChunkPos::new(at.x + x, at.y + y, at.z + z);
                    game.apply_remote_chunk(pos, Chunk::default());
                }
            }
        }
        assert!(game.remote_ready());
        Self {
            game,
            key: SpaceKey(0),
            note: Vec::new(),
            listed: false,
            // 到达时刻放在将来，显示的时间就恰好是清单里的时间。
            base: Instant::now() + Duration::from_secs(3600),
            now_ms: 1000,
            frames: 0,
        }
    }

    /// 收到一座环：`fill` 摆它的方块，`lap` 秒一圈。
    pub fn receive(&mut self, wrap: Wrap, fill: impl FnOnce(&VoxelGame, &mut Space), lap: f64) {
        let mut spaces = Spaces::new();
        self.key = spaces.create(Some(wrap));
        let space = spaces.get_mut(self.key).unwrap();
        fill(&self.game, space);
        let bytes = space.pack(&*self.game.registry_arc());
        self.game
            .apply_remote_deck_blocks(self.key.0, &bytes)
            .unwrap();
        let ring = Ring {
            seat: Seat {
                at: CENTER.as_dvec3().to_array(),
                turn: Quat::IDENTITY,
            },
            drive: Drive::steady(0, 0.0, 1.0 / lap),
        };
        self.note = encode_ring(&ring, None);
        self.listed = true;
        self.tell();
    }

    /// 让服务端的清单说这座环里没有主世界重力；本机自己开的下一份清单就盖掉了。
    pub fn vacuum(&mut self) {
        self.note.extend_from_slice(b"ring_gravity vacuum\n");
        self.tell();
    }

    fn tell(&mut self) {
        let rings = if self.listed {
            vec![(self.key.0, self.note.clone())]
        } else {
            Vec::new()
        };
        let decks = RemoteDecks {
            now_ms: self.now_ms,
            received: self.base + Duration::from_millis(self.now_ms),
            rings,
            forges: Vec::new(),
            towers: Vec::new(),
        };
        self.game.apply_remote_decks(&decks).unwrap();
    }

    pub fn frame(&mut self, input: &FrameInput) -> mw_play::FrameOutput {
        self.frames += 1;
        self.now_ms = 1000 + self.frames * 1000 / 60;
        self.tell();
        self.game.frame(input, DT)
    }

    pub fn run(&mut self, frames: u32) {
        for _ in 0..frames {
            self.frame(&FrameInput::default());
        }
    }

    /// 服务端认定人站在入口。
    pub fn enter(&mut self) {
        self.run(1);
        self.game
            .correct_position([0.0; 3], Some((self.key.0, ENTRANCE)));
    }
}

/// 给熔星炉尺寸的小环铺三层表皮。
pub fn skinned(names: [&'static str; 3]) -> impl FnOnce(&VoxelGame, &mut Space) {
    move |game, space| {
        let skin = names.map(|n| game.registry().lookup(n).unwrap());
        pave(space, skin);
    }
}
