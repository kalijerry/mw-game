//! 从小世界与真实工厂采集确定性 [`SceneSnapshot`]。

use crate::rules::SceneRules;
use crate::runner::SceneRunner;
use crate::scene::DemoScene;
use crate::snapshot::{
    BatchSnapshot, BlockSnapshot, GeneratorSnapshot, MachineSnapshot, SceneSnapshot,
    StorageSnapshot,
};
use mw_machine::{Factory, MachineView, ResidentKind};
use mw_world::{BlockId, LocalPos, World, AIR, CHUNK_SIZE};
use std::collections::BTreeSet;

pub(crate) fn capture_snapshot(runner: &SceneRunner) -> SceneSnapshot {
    let blocks = snapshot_blocks(&runner.scene, &runner.rules, &runner.world);
    let (machines, generators, storages) =
        snapshot_devices(&runner.world, &runner.factory, &runner.rules);
    SceneSnapshot {
        scene_id: runner.scene.id.clone(),
        step_index: runner.step_index,
        total_steps: runner.scene.steps.len(),
        clock_ms: runner.clock_ms,
        caption: runner.current_caption().map(str::to_owned),
        camera: runner.current_camera().cloned(),
        blocks,
        machines,
        generators,
        storages,
        dropped_items: runner.dropped.clone(),
    }
}

fn snapshot_blocks(scene: &DemoScene, rules: &SceneRules, world: &World) -> Vec<BlockSnapshot> {
    let mut blocks = Vec::new();
    for chunk_pos in scene.bounds.chunks() {
        let Some(chunk) = world.chunk(chunk_pos) else {
            continue;
        };
        let origin = chunk_pos.origin();
        for ly in 0..CHUNK_SIZE {
            for lz in 0..CHUNK_SIZE {
                for lx in 0..CHUNK_SIZE {
                    let local = LocalPos::new(lx as u8, ly as u8, lz as u8);
                    let id = chunk.get(local);
                    if id == AIR {
                        continue;
                    }
                    let pos = origin.offset([lx, ly, lz]);
                    let raw = [pos.x, pos.y, pos.z];
                    if scene.bounds.contains(raw) {
                        blocks.push(BlockSnapshot {
                            pos: raw,
                            block: rules.block_name(id),
                        });
                    }
                }
            }
        }
    }
    blocks.sort_by_key(|b| b.pos);
    blocks
}

fn snapshot_devices(
    world: &World,
    factory: &Factory,
    rules: &SceneRules,
) -> (
    Vec<MachineSnapshot>,
    Vec<GeneratorSnapshot>,
    Vec<StorageSnapshot>,
) {
    let mut machines = Vec::new();
    let mut generators = Vec::new();
    let mut storages = Vec::new();
    for (pos, kind) in factory.resident_cells() {
        let block_id = world
            .chunk(pos.chunk())
            .map(|c| c.get(pos.local()))
            .unwrap_or(AIR);
        let block = rules.block_name(block_id);
        let raw = [pos.x, pos.y, pos.z];
        match kind {
            ResidentKind::Machine => {
                if let Some(m) = snapshot_machine(factory, rules, pos, block_id, block) {
                    machines.push(m);
                }
            }
            ResidentKind::Power => {
                if let Some(g) = factory.generator_view(pos) {
                    generators.push(GeneratorSnapshot {
                        pos: raw,
                        block,
                        max_output: g.max_output,
                        output: g.output,
                        fuel: g.fuel,
                        fuel_cap: g.fuel_cap,
                        free: g.free,
                        stall: g.stall.map(|s| format!("{s:?}")),
                    });
                } else if let Some(s) = factory.storage_view(pos) {
                    storages.push(StorageSnapshot {
                        pos: raw,
                        block,
                        stored: s.stored,
                        capacity: s.capacity,
                        charge_rate: s.charge_rate,
                        discharge_rate: s.discharge_rate,
                    });
                }
            }
            ResidentKind::Cable => {}
        }
    }
    machines.sort_by_key(|m| m.pos);
    generators.sort_by_key(|g| g.pos);
    storages.sort_by_key(|s| s.pos);
    (machines, generators, storages)
}

fn snapshot_machine(
    factory: &Factory,
    rules: &SceneRules,
    pos: mw_world::BlockPos,
    block_id: BlockId,
    block: String,
) -> Option<MachineSnapshot> {
    let id = factory.machines.machine_at(pos)?;
    let m = factory.plant.machine(id);
    let inputs = m
        .input
        .items()
        .into_iter()
        .map(|(i, n)| (rules.item_key(i), n))
        .collect();
    let outputs_raw = m.output.items();
    let outputs = outputs_raw
        .iter()
        .map(|&(i, n)| (rules.item_key(i), n))
        .collect();
    // 现货为 0 的槽位仍可能有在制批次预留量，需一并检查配方产物集合。
    let mut candidate_outputs: BTreeSet<u32> = outputs_raw.iter().map(|&(i, _)| i).collect();
    candidate_outputs.extend(rules.output_item_ids(block_id));
    let reserved_outputs = candidate_outputs
        .into_iter()
        .filter_map(|i| {
            let r = m.output.reserved(i);
            (r > 0).then(|| (rules.item_key(i), r))
        })
        .collect();
    let active_batches = m
        .batches()
        .into_iter()
        .map(|b| BatchSnapshot {
            seq: b.seq,
            recipe_id: b.recipe_id,
            progress_ms: b.progress_ms,
            duration_ms: b.duration_ms,
            power: b.power,
        })
        .collect();
    Some(MachineSnapshot {
        pos: [pos.x, pos.y, pos.z],
        block,
        tier: m.tier(),
        status: format!("{:?}", m.status()),
        inputs,
        outputs,
        reserved_outputs,
        active_batches,
        remaining_batches: m.remaining_batches(),
        energy_used: m.energy_used(),
    })
}
