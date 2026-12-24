//! 服务端战斗测试的建档：夜里露天的一块泥土地。

use super::rig::SEED;
use anyhow::Result;
use mw_mod_combat::host::COMBAT_STATE_DOMAIN;
use mw_runtime::{ModuleSet, StateStore, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta, ENVIRONMENT_DOMAIN};
use mw_world::environment::{Environment, TimeOfDay, DEFAULT_DAY_MS};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

const DIRT: BlockId = BlockId(1);

pub fn registry() -> Registry {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:dirt", 1)).unwrap();
    blocks
}

pub fn chunks() -> Vec<ChunkPos> {
    (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| ChunkPos::new(x, 0, z)))
        .collect()
}

/// 3x3 个区块：y = 0 的泥土地面，露天。世界从午夜起算，夜里露天地表也暗，敌怪可以刷出。
fn chunk() -> Chunk {
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), DIRT);
        }
    }
    chunk
}

/// 写入夜里的环境：新档默认从白天开始，白天露天地表是亮的，敌怪刷不出。
fn write_night(store: &mut DirStore) -> Result<()> {
    let mut env = Environment::new(DEFAULT_DAY_MS).map_err(anyhow::Error::msg)?;
    env.set_time_of_day(TimeOfDay::Midnight.phase_ms(DEFAULT_DAY_MS));
    store.write_state(ENVIRONMENT_DOMAIN, &env.to_bytes())?;
    Ok(())
}

/// 建档。`state` 是已有的 `combat_state` 域（单机存档带来的）；清单带工业线时一并注册它的方块。
pub fn make_save(
    dir: &Path,
    state: Option<Vec<u8>>,
    packs: &[mw_runtime::PackManifest],
) -> Result<Registry> {
    let mut blocks = registry();
    if packs.iter().any(|m| m.id == "machine") {
        let plan = mw_runtime::PackPlan {
            ordered: packs.to_vec(),
        };
        for stage in [
            mw_packs::BlockStage::Foundation,
            mw_packs::BlockStage::Structures,
            mw_packs::BlockStage::Tail,
        ] {
            mw_packs::builtin()
                .register_blocks_at(&plan, stage, &mut blocks)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
        }
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: SEED,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    store.begin_batch();
    for pos in chunks() {
        store.put(pos, &chunk());
    }
    write_night(&mut store)?;
    if let Some(bytes) = state {
        store.write_state(COMBAT_STATE_DOMAIN, &bytes)?;
    }
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}
