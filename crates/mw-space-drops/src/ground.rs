//! 直接读方块的地面，以及掉落物什么时候归某座环。
use mw_drops::{Boarding, Field, RADIUS};
use mw_ring::{Cell, FIELD_ENTER};
use mw_space::{Grid, Placed};
use mw_space_store::Space;
use mw_world::fluid::flow_vector;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 主世界的地面在这么多格以内，掉落物就落在那里，不被环吸走。登环的楼梯和桥靠它。
pub(crate) const PROP: i32 = 3;
/// 从多深的地方还能浮上环面，格。挖开的坑底、贴着地面散落的东西都在这以内。
const SUNK: f64 = -4.0;
/// 埋在方块里时每次往上挪多少，格。
const LIFT: f32 = 0.25;
/// 流水推动掉落物的快慢，格每秒。
const FLOW: f32 = 0.4;
const FLOW_MOST: f32 = 1.6;

/// 某一刻的一座大环。
#[derive(Clone, Copy)]
pub struct Deck<'a> {
    /// 空间编号。
    pub key: u32,
    /// 它的方块。
    pub space: &'a Space,
    /// 此刻的形状和姿态。
    pub placed: Placed,
}

/// 主世界和附近的大环。没载入的地方当作实心，掉落物不会掉进虚空。
pub struct Ground<'a> {
    /// 主世界的方块。
    pub world: &'a dyn BlockAccess,
    /// 方块表。
    pub registry: &'a dyn BlockRegistry,
    /// 掉落物能待的大环。
    pub decks: &'a [Deck<'a>],
}

fn at([x, y, z]: [i32; 3]) -> BlockPos {
    BlockPos::new(x, y, z)
}

impl Ground<'_> {
    pub(crate) fn hard(&self, cell: [i32; 3]) -> Option<bool> {
        let block = self.world.block(at(cell))?;
        Some(self.registry.is_solid(block) && !self.registry.is_liquid(block))
    }
}

impl Field for Ground<'_> {
    fn solid(&self, cell: [i32; 3]) -> bool {
        self.hard(cell).unwrap_or(true)
    }

    fn wet(&self, cell: [i32; 3]) -> bool {
        let block = self.world.block(at(cell));
        block.is_some_and(|b| self.registry.is_liquid(b))
    }

    fn flow(&self, cell: [i32; 3]) -> [f32; 2] {
        let f = flow_vector(self.world, self.registry, at(cell));
        let len = f[0].hypot(f[1]);
        if len < 1e-3 {
            return [0.0; 2];
        }
        let speed = (len * FLOW).min(FLOW_MOST);
        [f[0] / len * speed, f[1] / len * speed]
    }

    fn deck_solid(&self, space: u32, cell: [i32; 3]) -> Option<bool> {
        let deck = self.decks.iter().find(|d| d.key == space)?;
        let [u, h, s] = cell;
        if matches!(&deck.placed.grid, Grid::Ring(ring) if ring.is_frame(Cell { u, h, s })) {
            return Some(true);
        }
        let block = deck.space.get(at(cell));
        Some(self.registry.is_solid(block) && !self.registry.is_liquid(block))
    }

    fn board(&self, pos: [f32; 3], vel: [f32; 3]) -> Option<Boarding> {
        let decks = self.decks.iter().map(|d| (d.key, &d.placed));
        board(self, &|c| self.hard(c) == Some(true), decks, (pos, vel))
    }
}

/// 主世界里的一个掉落物该归哪座环。`prop` 回答主世界的一格是不是托得住它，没载入的不算。
pub(crate) fn board<'a>(
    field: &dyn Field,
    prop: &dyn Fn([i32; 3]) -> bool,
    decks: impl Iterator<Item = (u32, &'a Placed)>,
    (pos, vel): ([f32; 3], [f32; 3]),
) -> Option<Boarding> {
    let near = decks.filter_map(|(key, placed)| {
        let inner = placed.point_in(pos.map(f64::from));
        let within = matches!(placed.grid, Grid::Ring(_));
        (within && (SUNK..=FIELD_ENTER).contains(&inner[1])).then_some((key, placed, inner))
    });
    let (space, placed, inner) = near.min_by(|a, b| a.2[1].total_cmp(&b.2[1]))?;
    let [x, y, z] = pos.map(|v| v.floor() as i32);
    if (0..=PROP).any(|down| prop([x, y - down, z])) {
        return None;
    }
    // 环在转，但丢东西的人多半站在环上，所以只换方向，不减去环面的速度。
    let turn = placed.turn_at(inner).inverse();
    let mut pos = inner.map(|v| v as f32);
    let free = |p: [f32; 3]| {
        let corner = |i: u32| {
            let side = |k: u32| if i >> k & 1 == 0 { -RADIUS } else { RADIUS };
            [p[0] + side(0), p[1] + side(1), p[2] + side(2)].map(|v| v.floor() as i32)
        };
        (0..8).all(|i| field.deck_solid(space, corner(i)) == Some(false))
    };
    while !free(pos) {
        pos[1] += LIFT;
        if f64::from(pos[1]) > FIELD_ENTER {
            return None;
        }
    }
    let vel = turn.apply(vel.map(f64::from)).map(|v| v as f32);
    Some(Boarding { space, pos, vel })
}
