//! 掉落物脚下的地在服务端的样子。
//!
//! 掉落物在世界底座里推进，那里借不到地形，所以每次推进前先抄下每堆周围的几格。
use super::yard::Land;
use super::Decks;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_drops::{DropsSnapshot, Field, DROPS_ID};
use mw_world::fluid::flow_vector;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};
use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};

/// 掉落物自己的大小，加上一段推进里重力多带出来的路，格。
const MARGIN: f32 = 1.0;
/// 流水推动掉落物的快慢，格每秒，与单机相同。
const FLOW: f32 = 0.4;
const FLOW_MOST: f32 = 1.6;

/// 抄下来的一格。
#[derive(Clone, Copy)]
struct Spot {
    solid: bool,
    wet: bool,
    flow: [f32; 2],
}

impl Spot {
    /// 没载入的地方当作实心，掉落物不会掉进虚空。
    const UNKNOWN: Self = Self {
        solid: true,
        wet: false,
        flow: [0.0; 2],
    };

    fn read(world: &dyn BlockAccess, registry: &dyn BlockRegistry, at: BlockPos) -> Self {
        let Some(block) = world.block(at) else {
            return Self::UNKNOWN;
        };
        let wet = registry.is_liquid(block);
        let push = if wet {
            flow_vector(world, registry, at)
        } else {
            [0.0; 2]
        };
        let len = push[0].hypot(push[1]);
        let scale = if len < 1e-3 {
            0.0
        } else {
            (len * FLOW).min(FLOW_MOST) / len
        };
        Self {
            solid: registry.is_solid(block) && !wet,
            wet,
            flow: push.map(|v| v * scale),
        }
    }
}

/// 掉落域和宿主共用的一份地面，宿主写、掉落域读。
#[derive(Default)]
pub(in crate::authority) struct DropGround(RwLock<BTreeMap<[i32; 3], Spot>>);

impl DropGround {
    fn spot(&self, cell: [i32; 3]) -> Spot {
        let cells = self.0.read().unwrap_or_else(PoisonError::into_inner);
        cells.get(&cell).copied().unwrap_or(Spot::UNKNOWN)
    }
}

impl Field for DropGround {
    fn solid(&self, cell: [i32; 3]) -> bool {
        self.spot(cell).solid
    }

    fn wet(&self, cell: [i32; 3]) -> bool {
        self.spot(cell).wet
    }

    fn flow(&self, cell: [i32; 3]) -> [f32; 2] {
        self.spot(cell).flow
    }
}

/// 从 `pos` 以 `vel` 走 `seconds` 秒经过的格子。
fn reach(pos: [f32; 3], vel: [f32; 3], seconds: f32) -> impl Iterator<Item = [i32; 3]> {
    let end: [f32; 3] = std::array::from_fn(|i| pos[i] + vel[i] * seconds);
    let lo: [i32; 3] = std::array::from_fn(|i| (pos[i].min(end[i]) - MARGIN).floor() as i32);
    let hi: [i32; 3] = std::array::from_fn(|i| (pos[i].max(end[i]) + MARGIN).floor() as i32);
    (lo[0]..=hi[0]).flat_map(move |x| {
        (lo[1]..=hi[1]).flat_map(move |y| (lo[2]..=hi[2]).map(move |z| [x, y, z]))
    })
}

impl Decks {
    /// 掉落域要读的地面，见 [`AuthorityState::ground_drops`]。
    pub(in crate::authority) fn with_ground(mut self, ground: Arc<DropGround>) -> Self {
        self.ground = ground;
        self
    }
}

impl AuthorityState {
    /// 抄下每个掉落物周围的格子，够接下来 `ms` 毫秒用。每次推进掉落物之前调用。
    pub(in crate::authority) fn ground_drops(&mut self, ms: u64) -> Result<()> {
        let drops = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID);
        if drops.is_none_or(|(_, s)| s.drops.is_empty()) {
            return Ok(());
        }
        let registry = self.physics_blocks()?;
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?;
        let (_, drops) = self
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .context("missing drops")?;
        let world = Land(terrain);
        let seconds = ms as f32 / 1000.0;
        let mut cells = BTreeMap::new();
        for cell in (drops.drops.iter()).flat_map(|d| reach(d.pos, d.vel, seconds)) {
            cells.entry(cell).or_insert_with(|| {
                let [x, y, z] = cell;
                Spot::read(&world, &*registry, BlockPos::new(x, y, z))
            });
        }
        let ground = &self.decks.ground.0;
        *ground.write().unwrap_or_else(PoisonError::into_inner) = cells;
        Ok(())
    }
}
