//! 建新世界，独立服务端首次开服和单机新建世界共用：只写一份含方块表、出生点和生成器钉选的空存档，地形在有人走到时现生成。[`NewWorldSpec`] 是新建时能选的全部内容。

use super::block_table;
use anyhow::{anyhow, ensure, Context, Result};
pub use mw_cheats::{Gamerules, WorldOptions};
use mw_pack_host::{profile_packs, ACTIVE_KEY};
use mw_packs::{expedition::EXPEDITION_PRESET, BlockStage, Edition};
use mw_runtime::profile::{WorldProfile, RECORD_KEY};
use mw_runtime::{resolve_packs, PackPlan, SavedPacks, ENGINE_VERSION, SAVED_PACKS_RECORD_KEY};
use mw_sandbox::opening::{NEAR_ORES, STARTER_ORES};
use mw_save::{DirStore, WorldMeta};
use mw_world::{BlockId, BlockRegistry, Registry};
use mw_worldgen::guarantee::{GuaranteePreset, NearOre};
use mw_worldgen::versioning::{write_pin, GeneratorPin, DEFAULT_PRESET};
use mw_worldgen::StarterOre;
use mw_worldgen::{
    encode_overrides, new_world_with, Palette, SerialDispatch, SpawnPreset, FLAT_PRESET,
    FLAT_SURFACE, SKYBLOCK_PRESET,
};
use std::path::Path;

/// 存档元信息里记录新建世界默认游戏模式的键；缺省视为生存模式。
pub(super) const GAMEMODE_KEY: &str = "gamemode";
/// 创造模式在存档元信息中的取值。
pub(super) const CREATIVE_MODE: &str = "creative";

/// 新建世界的选择。
#[derive(Clone, Debug)]
pub struct NewWorldSpec {
    /// 世界种子。
    pub seed: i64,
    /// 主维度的生成器预设：默认、超平坦、固定地图或某个景观。
    pub preset: String,
    /// 世界类型。其中的玩法包记录按 `packs` 重算。
    pub profile: WorldProfile,
    /// 启用的玩法包标识。`None` 是服务端默认的一套。
    pub packs: Option<Vec<String>>,
    /// 是否创建为创造模式世界；默认 `false`（生存模式）。
    pub creative: bool,
    /// 完整版或轻量版，建好后不能改。轻量版要求启用工业玩法包。
    pub edition: Edition,
    /// 建档时选定的初始游戏规则；`None` 表示全部采用默认值。
    pub gamerules: Option<mw_cheats::Gamerules>,
    /// 建档时选定的世界选项（初始模式、难度、极限、奖励箱、世界预设）。
    pub world_options: Option<mw_cheats::WorldOptions>,
}

impl NewWorldSpec {
    /// 按默认预设、稳定类型和默认玩法包建。
    pub fn new(seed: i64) -> Self {
        Self {
            seed,
            preset: DEFAULT_PRESET.to_owned(),
            profile: WorldProfile::stable(),
            packs: None,
            creative: false,
            edition: Edition::Full,
            gamerules: None,
            world_options: None,
        }
    }

    /// 按废城探险固定地图预设、稳定类型和默认玩法包建。
    pub fn expedition(seed: i64) -> Self {
        Self {
            seed,
            preset: EXPEDITION_PRESET.to_owned(),
            profile: WorldProfile::stable(),
            packs: None,
            creative: false,
            edition: Edition::Full,
            gamerules: None,
            world_options: None,
        }
    }

    /// 从规范文本解析并写入建档初始游戏规则。
    pub fn with_gamerules_text(mut self, text: &str) -> Result<Self, String> {
        self.gamerules = Some(Gamerules::decode_text(text)?);
        Ok(self)
    }

    /// 从规范文本解析并写入建档世界选项。
    pub fn with_world_options_text(mut self, text: &str) -> Result<Self, String> {
        self.world_options = Some(WorldOptions::decode_text(text)?);
        Ok(self)
    }
}

/// 单机默认不开的玩法包，新世界也不开。
const NOT_IN_GAME: [&str; 2] = ["culture", "research"];

/// 要启用的玩法包按依赖排好。要了没编进来的包时报错。
pub(super) fn pack_plan(wanted: Option<&[String]>, edition: Edition) -> Result<PackPlan> {
    let all = mw_packs::builtin().manifests();
    if let Some(missing) = wanted
        .into_iter()
        .flatten()
        .find(|id| !all.iter().any(|m| m.id == id.as_str()))
    {
        anyhow::bail!("gameplay pack not available: {missing}");
    }
    let manifests = all
        .into_iter()
        .filter(|m| match wanted {
            Some(ids) => ids.iter().any(|id| id == m.id),
            None => !NOT_IN_GAME.contains(&m.id),
        })
        .chain(edition.manifest())
        .collect::<Vec<_>>();
    let plan =
        resolve_packs(ENGINE_VERSION, &manifests).map_err(|e| anyhow!("pack plan: {e:?}"))?;
    // 和开服同一条规矩：开不起来的组合这里就拒绝。
    super::packs::validate_groups(&plan)?;
    Ok(plan)
}

/// 新世界的方块表：按单机开局的装配顺序登记，再补上只有服务端认识的几种。
pub(super) fn block_registry(plan: &PackPlan) -> Result<Registry, String> {
    let packs = mw_packs::builtin();
    let mut blocks = Registry::new();
    Palette::register(&mut blocks)?;
    packs.register_blocks_at(plan, BlockStage::Foundation, &mut blocks)?;
    // 没开工厂时，底座的几种基础方块自己登记。
    if !plan.contains("machine") {
        mw_sandbox::blocks::register_basic_blocks(&mut blocks)?;
    }
    mw_sandbox::doors::register_door_blocks(&mut blocks)?;
    mw_sandbox::bed::register_bed_block(&mut blocks)?;
    mw_sandbox::charge::register_charge_blocks(&mut blocks)?;
    mw_sandbox::hopper::register_hopper_blocks(&mut blocks)?;
    mw_sandbox::crafter::register_crafter_block(&mut blocks)?;
    mw_sandbox::construction::register_construction_blocks(&mut blocks)?;
    mw_sandbox::rail::register_rail_blocks(&mut blocks)?;
    mw_circuit::register_blocks(&mut blocks)?;
    mw_sandbox::campfire::register_campfire_blocks(&mut blocks)?;
    mw_sandbox::casting_bed::register_casting_blocks(&mut blocks)?;
    packs.register_blocks_at(plan, BlockStage::Structures, &mut blocks)?;
    packs.ensure_blocks(plan, &mut blocks)?;
    packs.register_blocks_at(plan, BlockStage::Tail, &mut blocks)?;
    if plan.contains("machine") {
        mw_voyage::blocks::register_blocks(&mut blocks)?;
        mw_packs::realm_trophy::register_blocks(&mut blocks)?;
    }
    mw_sandbox::enchant::register_enchant_blocks(&mut blocks)?;
    mw_sandbox::mainline_blocks::register_mainline_blocks(&mut blocks)?;
    mw_sandbox::utility_blocks::register_utility_blocks(&mut blocks)?;
    mw_sandbox::omni::register_omni_block(&mut blocks)?;
    mw_circuit::register_actuator_blocks(&mut blocks)?;
    mw_sandbox::emitter::register_emitter_blocks(&mut blocks)?;
    mw_circuit::register_observer_blocks(&mut blocks)?;
    mw_sandbox::cartography::register_cartography_blocks(&mut blocks)?;
    let extra = block_table::build_reference()?;
    for index in 0..extra.len() {
        if let Some(def) = extra.def(BlockId(index as u32)) {
            if blocks.lookup(&def.name).is_none() {
                blocks.register(def.clone()).map_err(|e| e.to_string())?;
            }
        }
    }
    mw_sandbox::deposit::register_placed_ores(&mut blocks)?;
    Ok(blocks)
}

/// 全部玩法包装配出的完整方块表，和客户端同一套登记。服务端认方块属性只看它。
pub(super) fn full_registry() -> Result<Registry, String> {
    let ordered = mw_packs::builtin().manifests();
    block_registry(&PackPlan { ordered })
}

/// 按预设定出生点和要记下的保底方块。超平坦、固定地图和景观的出生点是固定的。
fn pick_spawn(seed: i64, preset: &str) -> Result<([i64; 3], String)> {
    let mut scratch = Registry::new();
    let palette = Palette::register(&mut scratch).map_err(anyhow::Error::msg)?;
    let fixed = |y: i64| Ok(([0, y, 0], encode_overrides(&[])));
    match preset {
        FLAT_PRESET | EXPEDITION_PRESET | SKYBLOCK_PRESET => return fixed(FLAT_SURFACE),
        DEFAULT_PRESET | mw_worldgen::LARGE_BIOMES_PRESET | mw_worldgen::AMPLIFIED_PRESET => {}
        other => {
            if let Some(parsed) = mw_worldgen::parse_flat_preset(other) {
                let layers = parsed.map_err(anyhow::Error::msg)?;
                return fixed(mw_worldgen::flat_surface_y(&layers));
            }
            if let Some(parsed) = mw_worldgen::parse_single_biome(other) {
                let _ = parsed.map_err(anyhow::Error::msg)?;
            } else {
                let vista = mw_worldgen::Vista::from_preset(other)
                    .with_context(|| format!("unsupported preset {other}"))?;
                return fixed(vista.ground(0, 0));
            }
        }
    }
    let near = NEAR_ORES.map(|(block, radius)| NearOre {
        block: block.to_owned(),
        radius,
    });
    let search = |near_ores| {
        new_world_with(
            seed,
            palette.clone(),
            &SpawnPreset::default(),
            &GuaranteePreset {
                near_ores,
                starter_ores: STARTER_ORES
                    .map(|(block, distance)| StarterOre {
                        block: block.to_owned(),
                        distance,
                    })
                    .to_vec(),
                starter_flora: true,
                ..GuaranteePreset::default()
            },
            1,
            &SerialDispatch,
        )
    };
    // 个别种子附近凑不齐这些矿，从表头起逐项放宽。
    let world = (1..=near.len())
        .fold(search(near.to_vec()), |found, skip| {
            found.or_else(|_| search(near[skip..].to_vec()))
        })
        .map_err(|e| anyhow!("no spawn point after {} candidates", e.candidates))?;
    let spawn = [world.spawn.x, world.spawn.y, world.spawn.z].map(i64::from);
    Ok((spawn, encode_overrides(&world.overrides)))
}

/// 在 `dir` 按 `spec` 建一个新世界，返回出生点。`dir` 里已有世界、预设不认识或玩法包缺失时报错。
pub fn create_world_with(dir: &Path, spec: &NewWorldSpec) -> Result<[i64; 3]> {
    ensure!(
        !dir.join("world.txt").exists(),
        "{} already holds a world",
        dir.display()
    );
    let plan = pack_plan(spec.packs.as_deref(), spec.edition)?;
    let blocks = block_registry(&plan).map_err(anyhow::Error::msg)?;
    // 空岛版只有一种地形，选了版本就定了预设。
    let preset = match spec.edition {
        Edition::Sky => SKYBLOCK_PRESET,
        Edition::Full | Edition::Light => &spec.preset,
    };
    if preset == EXPEDITION_PRESET {
        for name in mw_packs::expedition::STAGE_BLOCKS {
            ensure!(
                blocks.lookup(name).is_some(),
                "expedition preset requires block {name} (enable the blocks pack)"
            );
        }
    }
    let (spawn, overrides) = pick_spawn(spec.seed, preset)?;
    let mut meta = WorldMeta {
        seed: spec.seed,
        spawn: Some(spawn),
        ..WorldMeta::default()
    };
    meta.records.insert("overrides".into(), overrides);
    let pin = GeneratorPin {
        preset: preset.to_owned(),
        ..GeneratorPin::default()
    };
    write_pin(&mut meta.records, &pin);
    let profile = WorldProfile {
        packs: profile_packs(&plan),
        ..spec.profile.clone()
    };
    let packs = SavedPacks::from_plan(&plan).encode_text();
    meta.records.insert(RECORD_KEY.into(), profile.encode());
    meta.records
        .insert(SAVED_PACKS_RECORD_KEY.into(), packs.clone());
    meta.records.insert(ACTIVE_KEY.into(), packs);
    let mode_opts = spec.world_options.as_ref();
    if let Some(opts) = mode_opts {
        let word = if opts.hardcore {
            "survival"
        } else {
            opts.initial_mode.word()
        };
        meta.records.insert(GAMEMODE_KEY.into(), word.into());
        meta.records
            .insert(mw_cheats::WORLD_OPTIONS_META_KEY.into(), opts.encode_text());
    } else if spec.creative {
        meta.records
            .insert(GAMEMODE_KEY.into(), CREATIVE_MODE.into());
    }
    if let Some(rules) = &spec.gamerules {
        meta.records
            .insert(mw_cheats::GAMERULES_META_KEY.into(), rules.encode_text());
    }
    DirStore::create(dir.to_path_buf(), &blocks, meta).context("write new world")?;
    Ok(spawn)
}

/// 在 `dir` 建一个按 `seed` 生成的默认新世界，返回出生点。`dir` 里已有世界时报错。
pub fn create_world(dir: &Path, seed: i64) -> Result<[i64; 3]> {
    create_world_with(dir, &NewWorldSpec::new(seed))
}

/// 在 `dir` 建一个显式选用废城探险固定地图预设的新世界，返回出生点。`dir` 里已有世界时报错。
pub fn create_expedition_world(dir: &Path, seed: i64) -> Result<[i64; 3]> {
    create_world_with(dir, &NewWorldSpec::expedition(seed))
}
