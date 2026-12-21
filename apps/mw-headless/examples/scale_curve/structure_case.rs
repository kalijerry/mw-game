//! 多方块结构：成片的窑，每刻拆或补一块砖，并定期有区块重新载入。
use mw_mod_structure::{kiln_blueprint_json, kiln_bricks, StructureSite, KILN_BLOCKS};
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

/// 相邻窑的间距，互不接触。
const PITCH: i32 = 8;
const Y: i32 = 8;
/// 每多少刻有一个区块重新载入。
const LOAD_EVERY: usize = 20;

/// `n` 座成形的窑。
pub struct Kilns {
    world: World,
    site: StructureSite,
    controllers: Vec<BlockPos>,
    brick: BlockId,
    ticks: usize,
}

impl Kilns {
    /// 建 `n` 座窑，排成方阵，建完全部成形。
    pub fn build(n: usize) -> Self {
        let mut reg = Registry::new();
        let [ctrl, brick, port] =
            KILN_BLOCKS.map(|name| reg.register(BlockDef::solid(name, 0)).unwrap());
        let side = (n as f64).sqrt().ceil() as i32;
        let mut world = World::new();
        for x in -1..=side * PITCH / 16 + 1 {
            for z in -1..=side * PITCH / 16 + 1 {
                world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
            }
        }
        world.drain_events();
        let mut controllers = Vec::with_capacity(n);
        for i in 0..n as i32 {
            let at = BlockPos::new(i % side * PITCH, Y, i / side * PITCH);
            for [x, y, z] in kiln_bricks() {
                world.set_block(BlockPos::new(at.x + x, at.y + y, at.z + z), brick);
            }
            world.set_block(BlockPos::new(at.x - 1, at.y, at.z), port);
            world.set_block(at, ctrl);
            controllers.push(at);
        }
        let mut site = StructureSite::new(&reg, &[&kiln_blueprint_json()]).unwrap();
        let events = world.drain_events();
        site.apply(&world, &events);
        assert!(controllers.iter().all(|&p| site.formed(p)), "窑没有成形");
        Self {
            world,
            site,
            controllers,
            brick,
            ticks: 0,
        }
    }

    /// 单数刻拆一块砖，双数刻补回，轮流落在各座窑上。
    pub fn step(&mut self) {
        let turn = self.ticks / 2;
        // 与规模互质的步长，让相邻两次编辑离得远。
        let at = self.controllers[turn * 7_919 % self.controllers.len()];
        let broken = self.ticks % 2 == 0;
        let block = if broken { AIR } else { self.brick };
        self.world
            .set_block(BlockPos::new(at.x + 1, at.y, at.z), block);
        let mut events = self.world.drain_events();
        if self.ticks % LOAD_EVERY == 0 {
            events.push(WorldEvent::ChunkLoaded(at.chunk()));
        }
        self.site.apply(&self.world, &events);
        assert_eq!(self.site.formed(at), !broken);
        self.ticks += 1;
    }

    /// 已推进刻数与当前成形的窑数。
    pub fn digest(&self) -> u64 {
        let formed = self.controllers.iter().filter(|&&p| self.site.formed(p));
        (self.ticks as u64) << 32 | formed.count() as u64
    }
}
