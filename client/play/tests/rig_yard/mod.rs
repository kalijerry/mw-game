//! 不开世界的造型台架：地形由测试摆，规则走单机与服务端共用的 `FactoryState`，
//! 画面走联机客户端收区块与机器状态的那条路。
#![allow(dead_code)]

use glam::Vec3;
use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_play::{conduit_group, default_items, PackConfig, VoxelGame};
use mw_scene::voxel::{models::Models, parts_spec::Templates, rig::crowd::Stand};
use mw_stream::StreamConfig;
use mw_world::{body, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, Registry, World, AIR};
use std::sync::Arc;
use std::time::Duration;

pub fn models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let blocks = mw_pack_index::blocks_json(std::path::Path::new(dir)).unwrap();
    let mut models = Models::from_pack(&templates, &blocks, &conduit_group).unwrap();
    let rigs = mw_scene::voxel::rig::book::topics(dir.as_ref()).unwrap();
    models.add_rigs(&blocks, &rigs).unwrap();
    models
}

/// 区块只由测试装进来。
struct Sent;

impl ChunkSource for Sent {
    fn generate(&self, _: ChunkPos) -> Chunk {
        panic!("不能生成空气占位")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

/// 只收区块的联机客户端。
pub fn client(models: &Models) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let packs = PackConfig::default();
    VoxelGame::open_remote(models, Arc::new(Sent), Vec3::ZERO, cfg, packs).unwrap()
}

pub struct Yard {
    pub reg: Arc<Registry>,
    pub world: World,
    pub state: FactoryState,
    chests: Containers,
    /// 只管画面的联机客户端。
    pub view: VoxelGame,
    sent: u64,
}

impl Yard {
    /// 一片空气，玩家站在 `near` 前三格的石台上。
    pub fn new(near: BlockPos) -> Self {
        let mut view = client(&models());
        let reg = view.registry_arc();
        let (items, recipes) = default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        for x in -1..=5 {
            for y in 0..=3 {
                for z in -1..=1 {
                    world.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
                }
            }
        }
        world.drain_events();
        let chests = Containers::new(&*reg, 64);
        view.apply_remote_spawn([near.x as f64 + 0.5, near.y as f64, near.z as f64 - 2.5]);
        let mut yard = Self {
            reg,
            world,
            state,
            chests,
            view,
            sent: 0,
        };
        for x in -1..=1 {
            for z in -4..=-2 {
                yard.put(near.offset([x, -1, z]), "stone");
            }
        }
        yard
    }

    /// 放一块（整机连占位格一起补齐或倒下），交给工场。
    pub fn put(&mut self, at: BlockPos, name: &str) {
        let id = match name {
            "air" => AIR,
            _ => self.reg.lookup(&format!("base:{name}")).unwrap(),
        };
        self.world.set_block_with(at, id, &*self.reg);
        self.feed();
    }

    fn feed(&mut self) {
        let mut events = self.world.drain_events();
        body::mend(&mut self.world, &*self.reg, &events);
        events.extend(self.world.drain_events());
        self.state.on_events(&self.world, &events, &mut self.chests);
    }

    /// 走 `ms` 毫秒游戏时间，一步 50 毫秒。
    pub fn advance(&mut self, ms: u64) {
        for _ in 0..ms / 50 {
            self.state.advance(50).unwrap();
            self.feed();
        }
    }

    /// 把改过的地形发给客户端。
    pub fn show(&mut self) {
        self.sent += 1;
        let loaded: Vec<ChunkPos> = self.world.loaded().collect();
        for pos in loaded {
            let chunk = self.world.chunk(pos).unwrap().clone();
            self.view.apply_remote_scene(pos, self.sent, chunk, []);
        }
        self.view.frame(&Default::default(), 1. / 60.);
        assert!(self.view.remote_ready());
    }

    /// 把这几台机器此刻的动静告诉客户端，走一帧，取画面上的造型。
    /// 客户端每 200 毫秒（墙钟）重查一次样子，所以先等一下。
    pub fn tell(&mut self, at: &[BlockPos]) -> Vec<Stand> {
        std::thread::sleep(Duration::from_millis(210));
        let told: Vec<_> = at
            .iter()
            .map(|&p| ([p.x, p.y, p.z], self.state.motion(p)))
            .collect();
        self.view.tell_motions(&told);
        self.view.frame(&Default::default(), 1. / 60.);
        self.view.rig_stands()
    }
}
