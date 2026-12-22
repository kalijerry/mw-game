//! 信号电路的单机接线：右键拉杆与按钮，电路部件变化后重算。规则在 `mw-circuit`。
//!
//! 改动直接写本机世界，写出的格子下一帧照常走世界事件。联机时由服务端裁决。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_circuit::Write;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent};

impl VoxelGame {
    fn block_name(&self, at: BlockPos) -> Option<String> {
        let id = self.dim.streamer.world().block(at)?;
        Some(self.registry.def(id)?.name.clone())
    }

    fn write_circuit(&mut self, writes: Vec<Write>) {
        let reg = self.registry.clone();
        for (at, name) in writes {
            let Some(id) = reg.lookup(name) else {
                continue;
            };
            self.dim.streamer.world_mut().set_block_with(at, id, &*reg);
            self.dim.streamer.mark_interactive(at);
        }
    }

    /// 右键换状态的方块：木门、电路、开合件、谜题与实用方块，依次试。
    pub(crate) fn use_state_block(
        &mut self,
        at: BlockPos,
        now_ms: u64,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        self.life_toggle_door(at)
            || self.use_circuit(at, now_ms)
            || self.use_openable(at, survival, notes)
            || self.use_puzzle(at, survival, notes)
    }

    /// 右键 `at`：是拉杆或按钮则换挡并返回真。
    fn use_circuit(&mut self, at: BlockPos, now_ms: u64) -> bool {
        let Some(hit) = self.block_name(at).and_then(|n| mw_circuit::activate(&n)) else {
            return false;
        };
        if hit.momentary {
            self.dim.circuit.press(at, now_ms);
        }
        self.write_circuit(vec![(at, hit.next)]);
        true
    }

    /// 每帧一次：按钮与压力板回弹，再按这一帧变化过的电路部件重算。
    pub(crate) fn step_circuit(&mut self, events: &[WorldEvent], now_ms: u64) {
        let reg = self.registry.clone();
        let name = |id: BlockId| reg.def(id).map_or("", |d| d.name.as_str());
        let seeds: Vec<BlockPos> = events
            .iter()
            .filter_map(|e| match *e {
                WorldEvent::BlockChanged { pos, old, new } => {
                    mw_circuit::relevant(name(old), name(new)).then_some(pos)
                }
                _ => None,
            })
            .collect();
        let [x, y, z] = self.player.body.pos.to_array().map(|v| v.floor() as i32);
        let world = self.dim.streamer.world();
        let read = |p: BlockPos| Some(reg.def(world.block(p)?)?.name.clone());
        let mut writes = self
            .dim
            .circuit
            .step(&read, &[BlockPos::new(x, y, z)], now_ms);
        if !seeds.is_empty() {
            writes.extend(mw_circuit::settle(&read, &seeds));
        }
        self.write_circuit(writes);
    }
}
