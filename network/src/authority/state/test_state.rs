//! 发布测试用的最小宿主。
use super::*;
use crate::authority::srv_cmd_parse::ServerWorldState;
use crate::authority::wildlife::Wildlife;
use crate::sync::{Entity, Publication};
use mw_runtime::World;
use mw_session::{Config as SessionConfig, Server as SessionServer};
use mw_world::NameTable;
use std::collections::BTreeMap;
use std::sync::RwLock;
impl AuthorityState {
    pub(in crate::authority) fn for_test(
        world: World,
        blocks: Arc<NameTable>,
        items: Arc<NameTable>,
        publications: Arc<RwLock<BTreeMap<ChunkPos, Arc<Publication>>>>,
        published_drops: BTreeMap<ChunkPos, BTreeMap<u64, Entity>>,
    ) -> Self {
        let initial_ms = world.now_ms();
        let last_terrain_rev = world.revision(TERRAIN_ID).unwrap_or(0);
        let last_drops_rev = world.revision(DROPS_ID).unwrap_or(0);
        let dim = dim_slot::DimensionState {
            world,
            resident: Default::default(),
            evictable: Default::default(),
            residency: Default::default(),
            last_in_window: Default::default(),
            force_loaded: Default::default(),
            dirty_chunks: BTreeSet::new(),
            load_tickets: Default::default(),
            publish_dirty: BTreeSet::new(),
            published_drops,
            published_sleeping: Default::default(),
            published_beams: Default::default(),
            chunk_revs: BTreeMap::new(),
            last_terrain_rev,
            last_drops_rev,
            encoded_chunks: 0,
            publications,
            chests: super::super::chests::ChestHost::new(Arc::new(
                mw_sandbox::builtin().unwrap().0,
            )),
            wildlife: Wildlife::open(
                &mut mw_runtime::MemoryStore::default(),
                0,
                0,
                &BTreeSet::new(),
                Default::default(),
            )
            .unwrap(),
            circuit: super::super::circuit::CircuitHost::open(
                &mut mw_runtime::MemoryStore::default(),
                blocks.names(),
            )
            .unwrap(),
            copper_golems: super::super::copper_golem::CopperGolemHost {
                next_id: 1,
                ..Default::default()
            },
            decks: Default::default(),
            drop_field: Default::default(),
            space_drops: Default::default(),
            drop_sim_gate: Default::default(),
            drop_feed: Default::default(),
            forced_sim_chunks: Default::default(),
            sim_cache: Default::default(),
            factory: None,
            farm: None,
            husbandry: None,
            combat: None,
            warp_pearls: Default::default(),
            factory_lazy: None,
        };
        Self {
            dim,
            players: {
                let (items, recipes) = mw_sandbox::builtin().unwrap();
                super::super::players::Players::new(Arc::new(items), Arc::new(recipes))
            },
            grants: AuthorityGrants::new(),
            presence: Default::default(),
            packs: super::shared::PackHost {
                economy: None,
                waypoints: None,
                claims: None,
                custom: Default::default(),
                custom_swings: Default::default(),
            },
            debug: Default::default(),
            life: super::shared::PlayerLife {
                vitals: Default::default(),
                diets: super::super::diet::DietHost::new(
                    &mw_sandbox::builtin().unwrap().0,
                    mw_mod_diet::Intensity::Relaxed,
                    Default::default(),
                ),
                xp: Default::default(),
                dig: Default::default(),
                armor_ench: Default::default(),
                sleepers: Default::default(),
            },
            storage: super::shared::Persistence {
                save_dir: std::path::PathBuf::new(),
                pack_history: Default::default(),
                handoff: None,
                saving: Default::default(),
                store: None,
                unreadable: Default::default(),
            },
            online: super::shared::Sessions {
                sessions: SessionServer::new(SessionConfig::default()),
                srv_sessions: SessionServer::new(SessionConfig::default()),
                active_players: BTreeMap::new(),
                chat: Default::default(),
                announced: Default::default(),
                news: Default::default(),
                next_scene_rev: 2,
            },
            server: super::shared::ServerWorld {
                spawn: None,
                void_y: crate::save_read::DEFAULT_VOID_Y,
                world_seed: 0,
                world_info: (0, 1, "standard".into()),
                fixed_mountains: None,
                srv_world: ServerWorldState::default(),
                started: Default::default(),
            },
            tools: super::shared::Interactions {
                bells: Default::default(),
                campfires: Default::default(),
                casting: Default::default(),
                omni: Default::default(),
                area: Default::default(),
                sculpt: Default::default(),
                angling: super::super::fishing::Angling::new(0, true),
                relink: Default::default(),
                brewing: Default::default(),
                cauldrons: Default::default(),
                potion_clouds: Default::default(),
                cartography: Default::default(),
            },
            catalog: super::shared::Catalog {
                block_table: Arc::new(
                    super::super::block_table::BlockTable::build(
                        blocks.names(),
                        &mw_sandbox::builtin().unwrap().0,
                    )
                    .unwrap(),
                ),
                block_names: blocks.names().to_vec(),
                blocks,
                items,
                drops_enabled: true,
                explicit_items: true,
                combat_hulls: None,
                physics_blocks: None,
                deck_blocks: None,
                ecology_flags: None,
            },
            motion: super::shared::Motion {
                physics: Arc::new(mw_physics::PhysicsRegistry::with_defaults()),
                gravity: Default::default(),
                forces: super::super::forces::ForceHost::new(initial_ms),
            },
            route: super::shared::Dimensions {
                cur_dim: mw_worldgen::dimension::DimensionId::main(),
                dims: Default::default(),
                parked: Default::default(),
                maker: None,
                dim_spawns: Default::default(),
                loaders: Default::default(),
                dwell: mw_world::DwellTracker::new(mw_world::DEFAULT_DWELL_MS),
            },
            story: super::shared::Progression {
                voyage: Default::default(),
                supply: Default::default(),
                mainline: Default::default(),
                quest: Default::default(),
            },
        }
    }

    pub(in crate::authority) fn set_loader_for_test(
        &mut self,
        loader: Arc<crate::authority::service::loader::Loader>,
    ) {
        self.route
            .loaders
            .insert(self.route.cur_dim.clone(), loader);
    }

    pub(in crate::authority) fn add_extra_dim_for_test(
        &mut self,
        id: mw_worldgen::dimension::DimensionId,
        world: World,
        load_tickets: crate::authority::load_tickets::TicketHost,
    ) {
        let wildlife = Wildlife::open(
            &mut mw_runtime::MemoryStore::default(),
            0,
            world.now_ms(),
            &BTreeSet::new(),
            Default::default(),
        )
        .unwrap();
        let circuit = super::super::circuit::CircuitHost::open(
            &mut mw_runtime::MemoryStore::default(),
            &self.catalog.block_names,
        )
        .unwrap();
        let chests = super::super::chests::ChestHost::new(Arc::clone(self.chests.items()));
        let field = self.dimension_gravity(id.as_str());
        let accel = mw_physics::GravityField::sample(&field, id.as_str(), [0.0; 3], 0).accel;
        let mut slot = dim_slot::DimensionState::new(
            world,
            Arc::new(RwLock::new(BTreeMap::new())),
            chests,
            wildlife,
            (circuit, Default::default(), load_tickets),
            None,
            (Default::default(), Default::default()),
        );
        slot.wildlife.set_gravity(accel);
        slot.decks.set_dim_gravity(field);
        slot.space_drops.set_dim(id.as_str());
        slot.space_drops.set_dim_gravity(accel);
        self.route.parked.insert(id, slot);
    }
}
