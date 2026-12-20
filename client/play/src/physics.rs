//! 物理域接入单机宿主：流体、重力方块与支撑方块的推进。
//!
//! 每个维度实例各持一份 [`PhysicsState`]（域 `base:physics`）。每个调度步里：
//! 世界事件登记成通知（方块变化）与区块进出，再在只读视图上推进到本步末的游戏毫秒；物理只拟议格子变化，由地形域 `commit` 经 [`WorldWriter`] 写入世界。
//! 碎掉的方块换成物品，门的另一半同步处理。规则与步长见 `mw_mod_physics`。

use crate::actions::WorldWriter;
use crate::dropped::Dropped;
use crate::production::{Frame, PlayState};
use mw_mod_physics::{PhysicsRead, PhysicsState, Pos};
use mw_mod_terrain::{commit as terrain_commit, TerrainStage};
use mw_runtime::local::Interval;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Registry, World, WorldEvent};

/// 物理时钟落后调度时钟超过这个毫秒数，就直接对齐而不补算（维度停放后回来）。
const RESYNC_MS: u64 = 1_000;

/// 一个维度实例的物理状态。首次推进时按调度时钟建立。
#[derive(Default)]
pub(crate) struct Physics {
    state: Option<PhysicsState>,
}

struct Reader<'a> {
    world: &'a World,
    reg: &'a Registry,
}

impl PhysicsRead for Reader<'_> {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        self.world.block(BlockPos::new(pos[0], pos[1], pos[2]))
    }

    fn registry(&self) -> &dyn BlockRegistry {
        self.reg
    }
}

/// `base:terrain` 的 PreSim 钩子：吸收世界事件并把物理推进到本步末。
pub(crate) fn run_hook(p: &mut PlayState, f: &mut Frame<'_>, t: Interval) -> bool {
    let reg = f.registry;
    let state = f
        .physics
        .state
        .get_or_insert_with(|| PhysicsState::at(t.from));
    if t.to > state.now_ms().saturating_add(RESYNC_MS) {
        state.resync(t.from);
    }
    let world = f.streamer.world();
    let read = Reader { world, reg };
    let (mut changed, mut gone) = (Vec::new(), Vec::new());
    for e in f.terrain_events {
        match *e {
            WorldEvent::BlockChanged { pos, .. } => changed.push([pos.x, pos.y, pos.z]),
            WorldEvent::ChunkLoaded(c) => state.notify_chunk(&read, [c.x, c.y, c.z]),
            WorldEvent::ChunkUnloaded(c) => gone.push([c.x, c.y, c.z]),
        }
    }
    if !gone.is_empty() {
        state.forget_chunks(&gone);
    }
    changed.sort_unstable();
    changed.dedup();
    for pos in changed {
        state.notify_changed(&read, pos);
    }
    let proposed = state.advance(&read, t.to);
    let mut terrain = TerrainStage::default();
    for (pos, block) in proposed.sets {
        terrain.set(pos, block);
    }
    let broke = proposed.broke;
    let touched = !terrain.is_empty();
    if !terrain.is_empty() {
        let mut writer = WorldWriter {
            world: f.streamer.world_mut(),
            reg,
            refused: 0,
        };
        terrain_commit(&mut writer, &mut p.actions.terrain, &terrain, t.to);
        if writer.refused > 0 {
            eprintln!("物理：世界拒绝了 {} 格已核对的写入", writer.refused);
        }
        // 变更已经由世界事件反馈给下一帧的通知，这里不必再留待发队列。
        p.actions.terrain.take_changes();
    }
    for (pos, block) in broke {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        crate::doors::break_door_partner(f.streamer.world_mut(), reg, at, block);
        if let Some(item) = f.bindings.item_of(block) {
            f.drops.push(Dropped {
                pos: at,
                items: vec![(item.0, 1)],
                fluids: Vec::new(),
            });
        }
    }
    touched
}
