//! 开服装配：读一致的存档，恢复各玩法宿主，重放交接日志，再开放入场。
use super::{build_post, dim_build, AuthorityState, Built};
use crate::authority::fishing::Angling;
use crate::authority::{
    pack_wire::{content, Tables},
    packs::Resolved,
    pool::prepare_world,
    publish::{build_items_with_catalog, build_publications},
    service::AuthorityConfig,
    srv_cmd_parse::ServerWorldState,
    terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID},
    wildlife::Wildlife,
};
use crate::{save_read::load_consistent_save, sync::Publication};
use anyhow::{anyhow, Context, Result};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{DirStore, StateStore};
use mw_world::{ChunkPos, NameTable};
use mw_worldgen::versioning::{read_pin, DEFAULT_PRESET};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};
pub(in crate::authority) fn build_state(
    cfg: AuthorityConfig,
    positions: BTreeSet<ChunkPos>,
    publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
    ledger: Arc<mw_session::ReceiptLedger>,
    dims: Arc<crate::dimension::DimGate>,
    (clock, replay_before): (crate::authority::clock::Clock, u64),
) -> Result<Built> {
    let mut save = load_consistent_save(&cfg.save_dir, &positions, &cfg.publish)?;
    let mut store = DirStore::open_readonly(&cfg.save_dir, &save.blocks)?;
    let packs = Resolved::open(&cfg, &save.meta, &mut store)?;
    crate::authority::pack_wire::prepare_blocks(&packs.plan, &mut save.blocks)?;
    let custom = cfg.server_packs.clone();
    let own_blocks = content::prepare_blocks(&custom, &mut save.blocks)?;
    crate::authority::voyage::open_far(&mut save, &cfg);
    crate::authority::mainline::dims::open_base_dims(&mut save, &cfg);
    for def in save.dimensions.iter().filter(|d| !d.id.is_main()) {
        dims.declare(def.id.clone());
    }
    let block_names = crate::save_read::block_names(&save.blocks);
    let blocks = Arc::new(NameTable::from_registry(&save.blocks));
    let initial_chunks = build_post::initial_chunks(&cfg, &positions, &mut save.chunks)?;
    let mut store = DirStore::open_readonly(&cfg.save_dir, &save.blocks)?;
    let has_runtime = store.read_state("runtime-meta")?.is_some();
    let drops_enabled = !crate::save_read::is_drops_disabled(&save.meta, &cfg.publish);
    let drop_field = crate::authority::drop_field::ServerDropField::default();
    let physics = Arc::new(crate::authority::pack_wire::physics_registry(&packs.plan)?);
    drop_field.set_names(block_names.clone());
    drop_field.set_physics(Arc::clone(&physics));
    let space_drops = crate::authority::drop_space::ServerSpaceDrops::default();
    let drop_sim_gate = mw_mod_drops::SimGate::new();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*blocks).clone(), initial_chunks));
    if drops_enabled {
        let legacy = (!has_runtime)
            .then(|| store.read_state("drops"))
            .transpose()?
            .flatten();
        crate::authority::pack_wire::add_drops_with_field(
            &mut set,
            Some(&packs.plan),
            &blocks,
            legacy,
            Arc::new(drop_field.clone()),
            Arc::new(space_drops.clone()),
            drop_sim_gate.clone(),
        );
    }
    set.with_pack_plan(packs.plan.clone());
    let (budget, world_threads) = prepare_world(&mut set, &save.meta, cfg.thread_mode)?;
    let mut world = set
        .build(WorldConfig {
            tick_ms: cfg.tick_ms,
            threads: world_threads,
            ..Default::default()
        })
        .map_err(|e| anyhow!("authority world build {e:?}"))?;
    let mut online = super::shared::Sessions::new(&ledger, cfg.initial_revision);
    if packs.load(&mut world, &mut store)? {
        online.restore(&mut store, ledger)?;
    }
    let order = store.read_state(mw_items::ORDER_DOMAIN)?;
    let order = order.map_or(Ok(Vec::new()), |b| mw_items::decode_order(&b));
    let order = order.map_err(|e| anyhow!("item order {e:?}"))?;
    let (item_reg, recipes) =
        crate::authority::pack_wire::catalog(&packs.plan, cfg.items.clone(), &order, &custom)?;
    // 外面给了物品表时配方是空的，工厂仍要完整的一套，编号跟着给的表。
    let tables = Arc::new(match &cfg.items {
        Some(given) if packs.plan.contains("machine") => {
            Tables::matching(&packs.plan, given, &custom)?
        }
        _ => Tables {
            items: Arc::clone(&item_reg),
            recipes: Arc::clone(&recipes),
        },
    });
    let chests = crate::authority::chests::ChestHost::load(&mut store, item_reg.clone())?
        .with_sim(recipes.clone(), world.now_ms()); // 容器域损坏即拒绝开服。
                                                    // 体征与饮食分片：损坏拒绝开服，缺失按新玩家默认（饮食用配置强度）。
    let vitals = crate::authority::vitals::VitalsHost::load(&mut store)?;
    let diets = crate::authority::diet::DietHost::load(&mut store, &item_reg, cfg.diet_level)?;
    let (hosts, mut block_table) = crate::authority::pack_wire::open(
        &packs.plan,
        &mut store,
        &item_reg,
        (&block_names, &save.blocks),
        save.meta.seed,
        world.now_ms(),
    )?;
    content::learn_blocks(&mut block_table, &own_blocks, &item_reg);
    let wildlife = Wildlife::open_with(
        &mut store,
        save.meta.seed,
        world.now_ms(),
        &positions,
        cfg.wildlife,
        &content::actor_kinds(&packs.plan, &custom),
    )?;
    let circuit = crate::authority::circuit::CircuitHost::open(&mut store, &block_names)?;
    let main = mw_worldgen::dimension::DimensionId::main();
    let decks = crate::authority::decks::Decks::open_in(&mut store, &save.blocks, main.as_str())?;
    let mainline = crate::authority::mainline::MainlineHost::open(&mut store, save.meta.seed)?;
    let combat = crate::authority::combat::open(
        &packs.plan,
        &mut store,
        (save.meta.seed, world.now_ms()),
        &wildlife,
        (&item_reg, &block_names),
    )?;
    let factory = crate::authority::factory::FactoryHost::for_plan_ordered(
        &packs.plan,
        &save.blocks,
        (save.meta.seed, world.now_ms()),
        &tables,
        &mut store,
    )?;
    let load_tickets = crate::authority::load_tickets::TicketHost::open(
        &mut store,
        save.meta.spawn,
        cfg.spawn_load_radius,
        cfg.grants.positions(),
    )?;
    let legacy = order.is_empty().then_some(&save.drops);
    let names = content::item_names(&custom, &save.item_names)?;
    let (items, explicit_items) = build_items_with_catalog(&names, legacy, &item_reg);
    let items = Arc::new(items);
    let terrain_snap = world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?
        .1;
    drop_field.set_table(Arc::clone(&block_table));
    drop_field.sync(world.revision(TERRAIN_ID).unwrap_or(0), terrain_snap);
    let drops_snap = drops_enabled
        .then(|| world.snapshot_of::<DropsSnapshot>(DROPS_ID).map(|(_, s)| s))
        .flatten();
    if drops_snap.is_some_and(|s| s.drops != save.drops.drops) {
        return Err(anyhow!("conflicting drops domains"));
    }
    let (pubs, published_drops) = build_publications(
        &positions,
        (cfg.initial_revision, save.meta.seed),
        &terrain_snap.chunks,
        drops_snap,
        &blocks,
        &items,
        explicit_items,
    )?;
    let msg = "publications unavailable";
    *publications.write().map_err(|_| anyhow!(msg))? = pubs;
    let handoff = crate::authority::handoff::open_with(&cfg.save_dir, cfg.journal_retention)?;
    let applied_upto = crate::authority::handoff::applied_upto(&mut store, &handoff)?;
    let (regional, initial_ms) = (cfg.grants.regional(), world.now_ms());
    let last_terrain_rev = world.revision(TERRAIN_ID).unwrap_or(0);
    let last_drops_rev = world.revision(DROPS_ID).unwrap_or(0);
    let pin = read_pin(&save.meta.records).map_err(|e| anyhow!("generator pin: {e}"))?;
    let mut state = AuthorityState {
        dim: super::dim_slot::DimensionState {
            world,
            resident: Default::default(),
            evictable: Default::default(),
            residency: Default::default(),
            last_in_window: Default::default(),
            force_loaded: Default::default(),
            dirty_chunks: BTreeSet::new(),
            load_tickets,
            publish_dirty: BTreeSet::new(),
            published_drops,
            published_beams: Default::default(),
            chunk_revs: BTreeMap::new(),
            last_terrain_rev,
            last_drops_rev,
            encoded_chunks: 0,
            publications,
            chests,
            wildlife,
            circuit,
            decks,
            drop_field,
            space_drops,
            drop_sim_gate,
            forced_sim_chunks: Default::default(),
            sim_cache: Default::default(),
            factory,
            farm: hosts.farm,
            husbandry: hosts.husbandry,
            combat,
            factory_lazy: None,
        },
        players: super::super::players::Players::for_world(item_reg, recipes, &save.meta.records),
        grants: cfg.grants,
        presence: Default::default(),
        packs: super::shared::PackHost {
            economy: hosts.economy,
            waypoints: hosts.waypoints,
            claims: hosts.claims,
            custom,
            custom_swings: Default::default(),
        },
        debug: Default::default(),
        life: super::shared::PlayerLife {
            vitals,
            diets,
            xp: Default::default(),
            dig: Default::default(),
            armor_ench: Default::default(),
            sleepers: Default::default(),
        },
        storage: super::shared::Persistence {
            save_dir: cfg.save_dir.clone(),
            pack_history: packs.history,
            handoff: Some(handoff),
            saving: Default::default(),
            unreadable: Default::default(),
        },
        online,
        tools: super::shared::Interactions {
            bells: Default::default(),
            campfires: crate::authority::hand_use::campfire::Campfires::open(&mut store)?,
            casting: crate::authority::hand_use::casting::CastingHost::open(&mut store)?,
            omni: crate::authority::hand_use::omni::OmniHost::open(&mut store)?,
            area: crate::authority::area::AreaLog::open(&mut store)?,
            sculpt: Default::default(),
            angling: Angling::open(save.meta.seed, pin.preset == DEFAULT_PRESET, &mut store)?,
            relink: crate::authority::hand_use::realm_relink::RelinkHost::open(&mut store)?,
        },
        server: super::shared::ServerWorld {
            spawn: save.meta.spawn,
            world_seed: save.meta.seed as u64,
            world_info: (save.meta.seed, pin.version, pin.preset),
            srv_world: ServerWorldState::load(&packs.plan, &mut store, &save.meta.records)?,
            started: clock,
        },
        catalog: super::shared::Catalog {
            block_table,
            block_names,
            blocks,
            items,
            drops_enabled,
            explicit_items,
        },
        motion: super::shared::Motion {
            physics,
            gravity: Default::default(),
            forces: crate::authority::forces::ForceHost::new(initial_ms),
        },
        route: super::shared::Dimensions {
            cur_dim: mw_worldgen::dimension::DimensionId::main(),
            dims: Arc::clone(&dims),
            parked: BTreeMap::new(),
            maker: None,
            dim_spawns: BTreeMap::new(),
            loaders: BTreeMap::new(),
            dwell: mw_world::DwellTracker::new(cfg.dwell_retain_ms),
        },
        story: super::shared::Progression {
            voyage: crate::authority::voyage_ledger::VoyageHost::open(&mut store)?,
            supply: crate::authority::supply::SupplyHost::open(&mut store)?,
            mainline,
            quest: hosts.quest,
        },
    };
    let handles = build_post::attach_and_recover(
        &mut state,
        &save.dimensions,
        &cfg.save_dir,
        dim_build::Host {
            positions: &positions,
            regional,
            seed: save.meta.seed,
            wildlife: cfg.wildlife,
            policy: packs.runtime_policy,
            spawn_load_radius: cfg.spawn_load_radius,
            tables: &tables,
        },
        (applied_upto, replay_before),
    )?;
    Ok((state, budget, packs.info, handles))
}
