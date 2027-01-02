//! 本包对外的名称，由包根统一转出，外部仍按 `mw_play::名称` 使用。玩法包相关的在 `pack_exports`。

pub use crate::actions::{
    encode_aim, Action, ActionResult, ContainerOp, HandoffKind, InvOp, Reject, ACTIONS_ID,
    BREAK_NO_DROP, BREAK_TO_GROUND, FROM_CURSOR, FROM_HELD, LOCAL_PLAYER,
};
pub use crate::actors::{WANDERER_KIND, WANDERER_SPEC, WANDERER_TILE_BLOCK};
pub use crate::actors_save::{
    decode_actor_names, encode_actor_names, ACTORS_DOMAIN, ACTOR_CLOCK_DOMAIN, ACTOR_NAMES_DOMAIN,
};
pub use crate::area_tool::is_area_builder;
pub use crate::base_state::{BaseSnapshot, CHESTS_ID, FURNACES_ID};
pub use crate::blocks::{Hotbar, HOTBAR_NAMES};
pub use crate::booms::Boom;
pub use crate::boss_cue::{build_boss_cue, BossCueView, BossMovePattern, BossTelegraphPhase};
pub use crate::build_qol::{BuildAssist, GhostPreview, RangePreview};
pub use crate::chests::{Chest, ChestStack, Chests, SharedChest, CHEST_SLOTS};
pub use crate::collapse_fx::{
    apply_water_current_drag, map_block_to_drop, CollapseDropEvent, CollapseDropItem,
    CollapseLootLedger,
};
pub use crate::combat_hud::{CombatHudView, CombatVictorySummary, EliteTargetView, TrialHudPhase};
pub use crate::combat_motion::{
    hurt_intensity, ActorHurtEvent, HURT_FADE_MS, HURT_HOLD_MS, HURT_TINT, HURT_TOTAL_MS,
};
pub use crate::creative::{held_mining_tool, is_weapon};
pub use crate::crew_status::CrewStatusView;
pub use crate::debug_probe::{unpack_light, LightLevels};
pub use crate::dimension_api::main_dimension_slug;
pub use crate::dimension_travel::{
    parse_dimension_name, Arrival, DimensionRegistry, DimensionTransfer, Landing,
};
pub use crate::discovery_log::{
    band_at_y, BandAtmosphere, BiomeBand, DiscoveryKind, DiscoveryLog, DiscoveryProgress,
};
pub use crate::doors::{
    break_door_partner, cleanup_orphaned_doors, place_door, toggle_door, DoorIds,
};
pub use crate::drop_smooth::{DropCoverage, DropFeedEvent, DropFeedFrame, DropFeedItem};
pub use crate::dropped::Dropped;
pub use crate::expedition_hud::{
    ExpeditionHudState, ExpeditionOrderItem, ExpeditionOrderSnapshot, ExpeditionPowerPriority,
    ExpeditionPowerSnapshot, ExpeditionReportSnapshot, ExpeditionServiceSnapshot,
    ExpeditionSnapshotInput, ExpeditionStopReason, ExpeditionVictorySummary,
};
pub use crate::far_terrain::{FarKey, FarSource, FarSources, FarTerrain, HamletClearings};
pub use crate::fishing_view::BobberView;
pub use crate::furnaces::{
    fuel_burn_ms, is_fuel_only, Furnace, FurnaceCell, FurnaceStack, FurnaceWrite, Furnaces,
    SharedFurnace, FURNACE_BLOCK, FURNACE_FUEL_SLOT, FURNACE_INPUTS, FURNACE_OUTPUT_SLOT,
    FURNACE_SLOTS,
};
pub use crate::fx_events::FxEvent;
pub use crate::game::{FrameOutput, LoadingReadiness, VoxelGame};
pub use crate::hotbar_presets::{HotbarPresets, PresetSlot, MAX_PRESET_FILE_BYTES, PRESET_COUNT};
pub use crate::hunger::{level_key, level_of, HungerView, EAT_MS};
pub use crate::life::{Death, StatusEffectHud, VitalsView};
pub use crate::load_tickets::LOCAL_TICKET_OWNER;
pub use crate::look_extra::{LookLine, LookProvider, LookTarget};
pub use crate::look_info::LookInfo;
#[cfg(feature = "factory")]
pub use crate::look_remote::{is_look_only, is_status_only};
pub use crate::magic_hud::{MagicHudState, MagicVictorySummary, MagicWarpSeverity};
pub use crate::mainline_hud::{
    has_factory_pack_id, MainlineHudState, MainlineSnapshotInput, MainlineVictorySummary,
};
pub use crate::models::conduit_group;
pub use crate::ore_audio_cue::{resolve_ore_audio_key, select_ore_audio_cue, OreAudioCue};
pub use crate::physics_api::PhysicsProgress;
pub use crate::pick::Pick;
pub use crate::player_host::{PlayerHost, PlayerLoadError};
pub use crate::registry_setup::{
    base_items, build_physics_with, default_blocks, default_items, edition_items, physics_registry,
};
pub use crate::remote::{decode_server_inventory, RemoteClick, RemoteCmd, RemoteEnchant, Tell};
pub use crate::remote_life::{RemoteActor, RemoteDrop};
pub use crate::rope_use::{
    build_rope_visual, RopeAction, RopeCue, RopeTarget, RopeTool, RopeVisual, ROPE_COOLDOWN_MS,
    ROPE_ITEM, ROPE_MAX_RANGE, ROPE_MIN_LENGTH,
};
pub use crate::sculpt::{RemoteSculpt, SculptBrushRequest, SculptRequest};
pub use crate::space_hud::{LaunchHudChip, SpaceDockBearing, SpaceHudMode, SpaceHudView};
pub use crate::spaces::{
    vehicle_blueprints, vehicle_hud_feedback, ArmorFxCue, ArmorFxKind, BlueprintKind,
    BlueprintPartView, BlueprintView, CenterKind, CenterPoint, Craft, CraftGuideKind, Dash,
    DashAttitude, DashHint, DashTelemetry, DeckPose, FleetEntryView, Gauge, NavalFxCue,
    NavalFxKind, RemoteDecks, RingPlan, RingSpinMode, SpaceBlockAction, SpaceBlockCue, Stance,
    VehicleAlert, VehicleCenterMarks, VehicleHudFeedback, VehicleHudInput,
};
pub use crate::spectacle_view::JukeboxView;
pub use crate::survey_client::SurveyClientState;
pub use crate::survival::{Bindings, Hand, Mode, Survival};
#[cfg(feature = "factory")]
pub use crate::tag_plates::TagPlate;
pub use crate::weather_storm::{
    sample_lightning_at, LightningSample, LightningStrike, StormConfig,
};
pub use mw_actions::base::locks as lock_ops;
pub use mw_actions::base::recipe_memory;
pub use mw_actions::chain::ChainRules;
pub use mw_actions::enchant::{
    catalyst_item, station_block, EnchantOp, EnchantOutcome, EnchantStation, ResonanceSummary,
    RouteOffer,
};
pub use mw_diet::Intensity;
#[cfg(feature = "factory")]
pub use mw_factory_host::{select_rule, HAND_SIEVE, SCRIPT_PREFIX};
pub use mw_mod_containers::Access as LockWindow;
pub use mw_mod_containers::Memory as CrafterMemory;
#[cfg(feature = "husbandry")]
pub use mw_pack_view::{HusbandrySnapshot, APIARY_SITES_ID, INDUSTRIAL_BLOCK, WOOD_BLOCK};
pub use mw_runtime::profile::{SimMode, WorldProfile};
pub use mw_runtime::{ActorSpec, Residency};
pub use mw_runtime::{
    MissingPackPolicy, PackPlan, PackRequirements, RequiredPack, RequirementMismatch, SavedPacks,
    SemVer, SimPool, ThreadBudget, ThreadMode, ENGINE_VERSION, SAVED_PACKS_RECORD_KEY,
};
pub use mw_sculpt::MirrorAxis;
pub use mw_space_walk::Footing;
pub use mw_vitals::DamageSource;
pub use mw_world::environment::{EnvironmentView, TimeOfDay, WeatherRegistry};
pub use mw_world::{
    LoadTicket, TicketBudget, TicketError, TicketSource, DEFAULT_PLAYER_TICKET_LIMIT,
    DEFAULT_SPAWN_LOAD_RADIUS, DEFAULT_TICKET_VERTICAL_RADIUS, DEFAULT_WORLD_TICKET_LIMIT,
};
pub use mw_worldgen::seed_from_text;
pub use mw_worldgen::trees::Canopy;
pub use mw_worldgen::vista::{View as VistaView, Vista};
pub use mw_worldgen::FLAT_PRESET;
#[cfg(feature = "factory")]
pub use {
    crate::arrow_use::ARROW_ITEM,
    crate::conduits::{Conduits, LabelerAction},
    crate::containers::Containers,
    crate::expedition::EXPEDITION_PRESET,
    crate::fluid_pipes::FluidPipes,
    crate::frequency::{FrequencyWindow, POUCH},
    crate::hall_print::parse_print,
    crate::labeler_use::{LabelRequest, LABELER_ITEM},
    crate::pipe_cargo::{
        item_color, CartMark, FaceMark, FaceMode, GateToolMark, Loco, PipeCargo, PipeFlow,
        TrainMark, Wagon, WorkshopMarks, FACE_STEPS,
    },
    crate::pipes::{FilterError, Pipes},
    crate::registry_setup::station_book,
    crate::remote::{QuickCmd, QuickReply},
    crate::site_api::goods_name,
    crate::structure_view::{CellState, PlanCell, PlanSheet},
    mw_actions::factory::{decode_bind, BIND_KEY, HAND as CMD_HAND, PROGRAM_KEY},
    mw_factory_host::{
        camera_volume, compartment_setting, filter_item, lane_item, list_item, parse_haul,
        parse_lane, parse_launch, parse_rail, parse_rule, recipe_item, rule_item, switch_item,
        use_notice_key, valve_item, CameraActor, CameraActorKind, CameraScene, CameraView,
        CameraVolume, CompartmentTankSettings, GeneratorFuel, GeneratorWindow, HallPrint,
        HaulSetting, Industry, MachineWindow, MissingRow, PipeWindow, PowerFeed, RailSetting,
        RecipeRow, RocketAct, RocketMark, SideTank, TankCell, TankWindow, TetherMark, WindowState,
        FILTER_PREFIX, HALL_PRINTS, LAUNCH_PREFIX, LIST_PREFIX, SITE_SPEC, UNSTEADY_IDLE,
    },
    mw_logistics::tag_look::{TagLook, NAME_MAX},
    mw_mod_structure::kiln_bricks,
    mw_packs::{
        gap_cell, open_door_cell, parse_draw, parse_put, parse_station_core, parse_station_valve,
        parse_take, SiteAction, SitePage, SiteValue, LAB_TERMINAL_BLOCK, SCRAM_ALL, SWITCH_OFF,
        SWITCH_ON,
    },
};
#[cfg(feature = "vault")]
pub use {
    crate::pattern_preview::PatternDraft,
    crate::vault_api::{VaultFilter, VaultLine},
    crate::vault_disks::{disk_stack, RackUse},
    crate::vault_region::REGION_ENTRY,
    mw_vault_host::{
        fluid_bucket_item, max_vault_craft_batches, plan_vault_craft, DiskUse as VaultDiskUse,
        OrderState, OrderView, VaultCraftConfig, EMPTY_BUCKET, FLUID_BUCKET_ML, MAX_MOVE_QTY,
    },
};

#[cfg(feature = "factory")]
pub use crate::sources::{given_sources, infusion_needs, source_book, with_sources};
pub use mw_packs::lamps::Fixture as ControlledFixture;
pub use mw_packs::quests;
pub use mw_packs::Edition;
