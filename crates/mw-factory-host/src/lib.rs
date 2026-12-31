//! 工厂线宿主胶水：把工业（机器、电网）、管线、储罐、多方块结构与热力站点收归同一份运行态。
//!
//! 单机（`mw-play`）与独立服务端（`mw-network`）共用本包，规则只写一次；宿主只负责喂世界事件、
//! 按游戏时间推进、存取存档域。本包是编排层（与 `mw-actions`、`mw-packs` 同层）：可依赖接线模块
//! 与规则库，反向不可；不含窗口、网络或图形，也不依赖宿主的箱子实现，箱子经 `ChestAccess` 接入。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod aboard;
mod alarms;
mod antimatter;
mod arrow_spec;
mod beam;
mod bioprocess;
mod block_spots;
mod blueprints;
mod camera;
mod camera_power;
mod camera_view;
mod card;
mod cargo_mark;
mod cart_mark;
mod chest_sync;
mod chunks;
mod circuit_link;
mod cold;
mod compute;
mod configure;
mod configure_route;
mod console_alarm;
mod control_room;
mod controllers;
pub use cold::COLD_SHORT;
pub use controllers::Restock;
mod conveyor_run;
mod core_sample;
mod cover_text;
mod craft_pump;
mod crank;
mod creative_use;
mod current;
mod docks;
mod domains;
mod drive;
mod drive_chests;
mod drive_takers;
mod endgame_dense_works;
mod endgame_drain;
mod endgame_drills;
mod endgame_gravity;
mod endgame_hot_line;
mod endgame_quantum;
mod endgame_state;
mod endgame_victory;
mod extraction;
pub use mw_mod_endgame_site::{FactoryVictory, Medal, Side, WarpMilestones};
mod face_mark;
mod fluid_mark;
pub mod frequency;
mod fuel;
mod gate_tool_mark;
mod gauges;
mod hall_print;
mod hand_in;
mod hand_sieve;
mod industry;
mod inline_host;
mod label_spec;
mod legacy_tank;
mod lone;
mod machine_window;
mod meter_log;
mod modules;
mod monitor;
mod motion;
mod mover;
mod oilfield;
mod optics_host;
mod outage;
mod output_tally;
mod pipe_cycle;
mod pipe_fault;
mod pipe_window;
mod pipes_run;
mod plan_sheet;
mod plant_host;
mod plant_reason;
mod plants;
mod pour;
mod power_view;
mod priority_use;
mod probe_card;
mod process;
mod pump_drive;
mod pumped_store;
mod radio_host;
mod recipe_api;
mod regulate;
mod remote_use;
mod residency;
mod rigs;
mod river_store;
mod river_use;
mod rules;
pub use card::{CoolingCard, LineCard, QuarryCard, SideTank, StorageCard};
pub use docks::DockSpot;
pub use gridline::GridCard;
pub use label_spec::{label_item, parse_label, LabelMarks, MAX_LABEL_CELLS, MAX_LABEL_LOOKS};
pub use mw_filter::SCRIPT_PREFIX;
pub use mw_logistics::tag_look::TagLook;
pub use mw_mod_contract::{builtin_book, SIGNALS as CONTRACT_SIGNALS};
pub use mw_mod_contract::{
    Kind as ContractKind, LotView, OfficeState, OfficeView as ContractView, Sample, SiteState,
    SiteView as ContractSiteView,
};
pub use mw_mod_gridline::Wire as WireMark;
pub use oilfield::{survey_field, survey_oil, WellBit, WellMud, OIL_SHORT};
pub use probe_card::ProbeCard;
pub use rules::select_rule;
pub use switch_card::SwitchCard;
mod contract;
mod park;
pub use mw_mod_utility::ParkView;
pub use mw_mod_utility::SIGNALS as PARK_SIGNALS;
pub use mw_mod_utility::{
    Account as ParkAccount, Class as ParkClass, Part as ParkPart, Short as ParkShort,
};
pub use park::park_class;
mod datacenter;
mod gridline;
mod haul;
mod highbay;
mod launch;
mod railway;
mod rocket_mark;
mod save;
mod seaport;
mod ship_mark;
mod site_beam;
mod site_climate;
mod site_family;
mod site_fluid;
mod site_generation;
mod site_hand;
mod site_haste;
mod site_host;
mod site_plan;
mod site_power;
mod site_prefix;
mod site_press;
mod site_signal;
mod site_specimen;
mod site_spill;
mod site_stock;
mod site_store;
mod site_supply;
mod slices;
mod source;
mod spectacle;
mod state;
mod state_save;
mod station_view;
mod stock_watch;
pub use control_room::{ControlRoomView, LoopReading};
pub use mw_instrument::{Effect, Process};
pub use regulate::RegulationView;
mod structure_shapes;
mod switch_card;
mod switch_use;
mod tank_window;
mod tether;
mod tether_mark;
mod tool_use;
mod use_block;
mod vacuum;
mod valve;
mod window;
mod window_codec;
mod works;
mod world_pump;
mod wrench;

pub use arrow_spec::{arrow_item, parse_arrow};
pub use blueprints::{is_process_controller, structure_blueprints};
mod deposit_extractor;
pub use camera_view::camera_volume;
pub use cargo_mark::{item_color, CargoMark};
pub use cart_mark::{CartMark, WorkshopMarks};
pub use chest_sync::{ChestSource, ChestSync, SourceSlot, WriteBack};
pub use circuit_link::CircuitLinks;
pub use core_sample::{core_sample, CORE_SAMPLE_COUNT};
pub use current::{charge_port, Current, DOCK_POWER, MOTOR_DRAW};
pub use datacenter::HallCompute;
pub use deposit_extractor::{is_deposit_extractor_tool, DEPOSIT_SURVEY_PROBE};
pub use domains::{ENDGAME_SITE, RESOLVER, SMELTER_IO, THERMAL, VAULT_TOWER};
pub use drive_takers::{arm_rules, ArmRules};
pub use face_mark::FaceMark;
pub use fluid_mark::{fluid_color, FluidMark};
pub use fuel::GeneratorFuel;
pub use gate_tool_mark::{GateToolMark, GATE_CHILLER_RIG, GATE_CRANE_RIG};
pub use hall_print::{hall_prints_of, hall_turn, HallPlan, HallPrint, PrintCell, HALL_PRINTS};
pub use industry::Industry;
pub use launch::LaunchHudSummary;
pub use machine_window::{
    CompartmentTankSettings, GeneratorWindow, MachineWindow, MissingRow, OutageRow, PowerFeed,
    ProcessIssueRow, ProcessPortRow, ProcessWindow, RecipeRow, WindowState, ASSEMBLY_LENGTH,
    ASSEMBLY_MISSING, ASSEMBLY_OCCUPIED, ASSEMBLY_OUTPUT_SPACE, COMPARTMENT_AUTO_FULL,
    COMPARTMENT_CELL_FULL, COMPARTMENT_CELL_MIXED, COMPARTMENT_TANK_BROKEN, COMPARTMENT_TANK_READY,
    CROWDED_IDLE, FORMING_CHANGING, FORMING_DRAINING, FORMING_MISSING_MOLD, HAND_SIEVE, NIGHT_IDLE,
    NO_HEAT_IDLE, NO_RECIPE_IDLE, NO_SEA_IDLE, NO_SURFACE_IDLE, NO_TIDE_IDLE, NO_WASTE_IDLE,
    PICK_RECIPE_IDLE, PIPE_BRANCH_IDLE, PIPE_CROWDED_IDLE, PIPE_LOOP_IDLE, PIPE_OPEN_IDLE,
    SINK_EMPTY_IDLE, STEAM_EXTRACTING, UNSTEADY_IDLE, WEAK_CABLE_IDLE, WEAK_CABLE_WAIT,
};
pub use meter_log::MeterReadout;
pub use motion::{Beat, Motion, Sight};
pub use mw_camera::{
    Actor as CameraActor, ActorKind as CameraActorKind, Scene as CameraScene,
    Volume as CameraVolume,
};
pub use mw_logistics::store::Lane;
pub use mw_machine::{press_line, Dropped, GridHealth, Haul, PowerClass};
pub use mw_mod_camera::CameraView;
pub use mw_mod_datacenter::Tally as HallTally;
pub use mw_mod_decay::Milestones as HotMilestones;
pub use mw_mod_dense::{self as dense_works, DenseDone};
pub use mw_mod_factory::compartment_spec::setting as compartment_setting;
pub use mw_mod_factory::{
    bay_item, faces_item, filter_item, lane_item, launch_item, list_item, parse_bay, parse_lane,
    parse_launch, parse_recipe, parse_rule, recipe_item, rule_item, switch_item, use_notice_code,
    use_notice_key, valve_item, LaunchOrder, FILTER_PREFIX, LAUNCH_PREFIX, LIST_PREFIX,
    RULE_PREFIX,
};
pub use mw_mod_factory::{
    cover_item, inline_item, parse_cover, parse_inline, parse_regulate, regulate_item, CoverWant,
    InlineWant, COVER_PREFIX, REGULATE_MAX,
};
pub use mw_mod_factory::{parse_haul, parse_rail, HaulSetting, RailSetting};
pub use mw_mod_haul::{
    LiftRefusal, Limit as HaulLimit, Stall as HaulStall, YardView, CARRIERS as HAUL_CARRIERS, JOBS,
    MAX_PARTS,
};
pub use mw_mod_highbay::{Stall as BayStall, WarehouseView};
pub use mw_mod_launch::{PadView, Phase as PadPhase, SiteStall, SiteView};
pub use mw_mod_plant::{BenchView, HallView, PortKind as PlantPort};
pub use mw_mod_quantum::QuantumDone;
pub use mw_mod_rail::{
    Loco, Stall as RailStall, StationView, TrainMark, Wagon, MAX_LINE, MAX_SLOT,
};
pub use mw_mod_seaport::{Berth, DockStall, DockView, Voyage, MAX_ROUTE};
pub use mw_mod_storage::PumpedReadout;
pub use mw_mod_tether::{Anchor, AnchorView, Stall as TetherStall, DOCK_SECTIONS};
pub use output_tally::{MachineOutput, PlantShipment};
pub use pipe_window::{PipeWindow, STOCK as COVER_STOCK};
pub use plan_sheet::{CellState, PlanSheet, DIAGRAM_LIMIT};
pub use plants::{is_plant_piece, plant_flows, plant_makes, plant_names, plant_steps, PlantStep};
mod demand_work;
pub use demand_work::{all_work, Work};
pub use mw_mod_tether::MAX_CLIMBERS;
pub use pour::{fluid_port, FluidPort, PourClock, DOCK_FLUID_IN, DOCK_FLUID_OUT, POUR_ML};
pub use radio_host::{cavity_below, RADIO_BUTTONS};
pub use rocket_mark::{RocketAct, RocketMark, ROCKET_BASE};
pub use ship_mark::{ShipMark, ShipPose};
pub use site_host::{Dismantled, SiteBinding, SiteHost, DOMAIN_PREFIX};
pub use site_press::{SiteCommand, SiteResolver, SITE_SPEC};
pub use state::FactoryState;
pub use state_save::{DeferredBlocks, SavedBlockPages};
pub use tank_window::{TankCell, TankWindow};
pub use tether_mark::{TetherMark, SEGMENT_TALL};
pub use tool_use::{tool_use, ToolEffect, CABLE_CUTTER};
pub use use_block::UseHandler;
pub use vacuum::{
    is_vacuum_card, vacuum_samples, VacuumCandidate, VacuumSite, SNAPSHOT_CARD, VACUUM,
    VACUUM_BLOCK,
};
pub use window::FactoryView;
pub use world_pump::WorldAccess;
pub use wrench::{is_wrench, wrench_removes, wrench_turns, WRENCH};
