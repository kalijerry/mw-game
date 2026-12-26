//! 熔岩：深层洞穴里的熔岩湖，以及水遇熔岩生成的岩石。
//!
//! 熔岩源 `base:lava` 和流动方块 `base:lava_flow1` 到 `flow7` 按流体规则流动（见 `mw_world::fluid_sim`）：
//! 蔓延 3 格，每 30 个游戏刻一步（比水慢六倍），不会自己长出新源。
//! 水与熔岩接触规则（通过 `Registry::set_fluid_contact` 登记）：
//! - 熔岩源邻接水（含顶面水落）变成火山玻璃 `volcanic_glass`；
//! - 流动熔岩邻接水（含顶面水落）变成冷却玄武岩 `cooled_basalt`。
//!   深层裂隙岩 `base:rift_stone` 由世界生成阶段 `mainline_ore` 在熔岩湖边缘确定性转化。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::palette::{solid, Adder, BlockId, FluidParams};
use mw_world::{BlockRegistry, Coord, Registry, AIR};

const LAVA: FluidParams = FluidParams {
    name: "base:lava",
    class: mw_world::FluidClass::Lava,
    max_flow: 3,
    tick_interval: 30,
    infinite: false,
    translucent: false,
    emission: 15,
};

/// 熔岩湖的液面：这个高度以下的洞穴空气都被熔岩占据。
pub const LAKE_TOP: Coord = 14;

/// 水与熔岩接触时的冷却场景。
///
/// 当前 `Registry::set_fluid_contact` 仅区分源与流动两档，顶面水落复用对应档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactCase {
    /// 熔岩源水平或下方邻接水。
    SourceAdjacentWater,
    /// 流动熔岩水平或下方邻接水。
    FlowAdjacentWater,
    /// 水落在熔岩源顶面。
    WaterAboveSource,
    /// 水落在流动熔岩顶面。
    WaterAboveFlow,
}

#[derive(Clone, Debug)]
pub struct Lava {
    pub source: BlockId,
    /// 水遇熔岩源生成的硬岩。
    pub glass: BlockId,
    /// 水遇流动熔岩生成的碎石类。
    pub basalt: BlockId,
}

impl Default for Lava {
    /// 登记前三项都以空气占位，登记调色板后才有实际编号。
    fn default() -> Self {
        Lava {
            source: AIR,
            glass: AIR,
            basalt: AIR,
        }
    }
}

impl Lava {
    pub(crate) fn register(
        reg: &mut Registry,
        adder: &mut Adder,
        water: BlockId,
    ) -> Result<Lava, String> {
        let (_kind, source) = adder.fluid(reg, LAVA)?;
        let glass = adder.add(reg, "volcanic_glass", solid(5000))?;
        let basalt = adder.add(reg, "cooled_basalt", solid(1800))?;
        let lava = Lava {
            source,
            glass,
            basalt,
        };
        lava.apply_water_contact(reg, water)?;
        Ok(lava)
    }

    /// 按冷却场景返回生成的岩石方块编号。
    pub const fn contact_block(&self, case: ContactCase) -> BlockId {
        match case {
            ContactCase::SourceAdjacentWater | ContactCase::WaterAboveSource => self.glass,
            ContactCase::FlowAdjacentWater | ContactCase::WaterAboveFlow => self.basalt,
        }
    }

    /// 将当前熔岩与水的接触规则写入注册表。
    pub fn apply_water_contact(&self, reg: &mut Registry, water: BlockId) -> Result<(), String> {
        let lava_kind = reg.fluid(self.source).ok_or("熔岩不是流体")?.kind;
        let water_kind = reg.fluid(water).ok_or("水不是流体")?.kind;
        reg.set_fluid_contact(lava_kind, water_kind, self.glass, self.basalt)
    }
}

/// 洞穴最深处的熔岩湖：`LAKE_TOP` 以下的洞穴空气换成熔岩源。放在洞穴之后。
pub struct LavaStage;

impl Stage for LavaStage {
    fn name(&self) -> &'static str {
        "lava"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let top = (oy + SIZE - 1).min(LAKE_TOP);
        for y in oy.max(1)..=top {
            for z in oz..oz + SIZE {
                for x in ox..ox + SIZE {
                    if chunk.get(x, y, z) == Some(AIR) {
                        chunk.set(x, y, z, ctx.palette.lava.source);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::Palette;
    use mw_world::{BlockAccess, BlockPos, Chunk, ChunkPos, FluidSim, World};

    fn test_world(base: [Coord; 3], stone: BlockId) -> (World, FluidSim) {
        let mut w = World::new();
        let cx = base[0].div_euclid(SIZE);
        let cy = base[1].div_euclid(SIZE);
        let cz = base[2].div_euclid(SIZE);
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    w.insert_chunk(ChunkPos::new(cx + dx, cy + dy, cz + dz), Chunk::default());
                }
            }
        }
        for z in 0..SIZE {
            for x in 0..SIZE {
                w.set_block(BlockPos::new(base[0] + x, base[1] + 4, base[2] + z), stone);
            }
        }
        w.drain_events();
        (w, FluidSim::new())
    }

    fn run_ticks(w: &mut World, sim: &mut FluidSim, reg: &Registry, now: &mut u64, ticks: u64) {
        for _ in 0..ticks {
            *now += 1;
            let ev = w.drain_events();
            sim.process_events(w, reg, &ev, *now);
            sim.step(w, reg, *now, 4096);
        }
    }

    #[test]
    fn contact_block_matches_registered_fluid_contacts() {
        let mut reg = Registry::new();
        let p = Palette::register(&mut reg).unwrap();
        let lava_kind = reg.fluid(p.lava.source).unwrap().kind;
        let water_kind = reg.fluid(p.water).unwrap().kind;
        let def = reg.fluid_kind(lava_kind).unwrap();
        assert_eq!(def.contacts.len(), 1);
        let c = def.contacts[0];
        assert_eq!(c.other, water_kind);
        assert_eq!(c.on_source, p.lava.glass);
        assert_eq!(c.on_flow, p.lava.basalt);
        assert_eq!(
            p.lava.contact_block(ContactCase::SourceAdjacentWater),
            c.on_source
        );
        assert_eq!(
            p.lava.contact_block(ContactCase::WaterAboveSource),
            c.on_source
        );
        assert_eq!(
            p.lava.contact_block(ContactCase::FlowAdjacentWater),
            c.on_flow
        );
        assert_eq!(p.lava.contact_block(ContactCase::WaterAboveFlow), c.on_flow);
    }

    #[test]
    fn water_falling_on_lava_top_cools_source_and_flow() {
        let mut reg = Registry::new();
        let p = Palette::register(&mut reg).unwrap();
        let lava_kind = reg.fluid(p.lava.source).unwrap().kind;
        let lava_flow = reg.fluid_block(lava_kind, 2).unwrap();
        let base = [0 as Coord, 0 as Coord, 0 as Coord];
        let (mut w, mut sim) = test_world(base, p.stone);
        let mut now = 0;

        let src_pos = BlockPos::new(6, 5, 6);
        let flow_pos = BlockPos::new(10, 5, 6);
        w.set_block(src_pos, p.lava.source);
        w.set_block(src_pos.offset([0, 2, 0]), p.water);
        w.set_block(flow_pos, lava_flow);
        w.set_block(flow_pos.offset([0, 2, 0]), p.water);
        run_ticks(&mut w, &mut sim, &reg, &mut now, 120);

        assert_eq!(w.block(src_pos), Some(p.lava.glass));
        assert_eq!(w.block(flow_pos), Some(p.lava.basalt));
    }

    #[test]
    fn lava_water_contact_is_deterministic_at_64bit_coords() {
        let mut reg = Registry::new();
        let p = Palette::register(&mut reg).unwrap();
        let base = [1_000_000_000_000 as Coord, 0, -1_000_000_000_000 as Coord];
        let pos_a = BlockPos::new(base[0] + 8, 5, base[2] + 8);
        let pos_b = pos_a.offset([1, 0, 0]);

        let (mut w1, mut s1) = test_world(base, p.stone);
        w1.set_block(pos_a, p.lava.source);
        w1.set_block(pos_b, p.water);
        let mut t1 = 0;
        run_ticks(&mut w1, &mut s1, &reg, &mut t1, 120);

        let (mut w2, mut s2) = test_world(base, p.stone);
        w2.set_block(pos_b, p.water);
        w2.set_block(pos_a, p.lava.source);
        let mut t2 = 0;
        run_ticks(&mut w2, &mut s2, &reg, &mut t2, 120);

        assert_eq!(w1.block(pos_a), Some(p.lava.glass));
        assert_eq!(w2.block(pos_a), Some(p.lava.glass));
        assert_eq!(w1.block(pos_a), w2.block(pos_a));
    }
}
