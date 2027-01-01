//! 车队：把世界里相连的方块变成载具，停稳后再放回去。
//!
//! 方块存在 `mw-space-store` 的附着空间里，物理交给 `mw-vehicle`，本包把两边对上：
//! 哪种方块多重、多耐撞、是什么部件，哪些方块算同一辆，撞碎和断开后两边一起改。
//! 不认识玩家、画面和存档文件，宿主负责接线。
//!
//! # 约定
//!
//! - 空间表 [`Spaces`] 由宿主持有，大环等别的空间也在里面；本包只动自己记过的空间。
//! - 车头由出发时的 [`Heading`] 决定，方块在空间里的坐标不转。
//! - [`Fleet::step`] 只看游戏时间，每秒 120 步（与 `mw_physics::PHYSICS_HZ` 对齐）。落后太多时丢掉多余的步数，不会越追越慢。
//! - 载具周围有区块没加载时冻结在原地，加载后原样继续。
//! - 联机时客户端不调用 [`Fleet::step`]，由 [`Playback`] 照服务端给的姿态摆放；
//!   自己开的那辆先在本机用同一套物理走，再和服务端对齐。
//! - 天然方块不会被带走，停在草地上的车不会把山一起开走。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod armor_fit;
mod armor_save;
mod armor_sync;
mod armor_view;
mod bodies;
mod catalog;
mod catch;
mod deploy;
mod dock;
mod edit;
mod fleet;
mod gather;
mod gauge;
mod ground;
mod guess;
mod heading;
mod helm;
mod hull;
mod hydraulics;
mod launch;
mod lead;
mod loose;
mod mirror;
mod motor;
mod moving;
mod note;
mod park;
mod pocket;
mod region;
mod regions;
mod rehome;
mod run;
mod seen;
mod slip;
mod sync;
mod telemetry;

pub use armor_fit::{armor_budget, FieldWork};
pub use armor_save::{
    armor_domain_raw_size, decode_armor_domain, encode_armor_domain, extract_armor, ArmorDomain,
    ARMOR_DOMAIN_VERSION, MINIMAL_ARMOR_DOMAIN_BYTES,
};
pub use armor_sync::{apply_armor_delta, pack_armor_delta, unpack_armor_delta, ArmorSyncTracker};
pub use armor_view::{ArmorView, SeamMark};
pub use bodies::orphans;
pub use catalog::{
    aggregate_cargo_mass, armor_cell_input, armor_material_for_block, cargo_delta_for_cell,
    shape_volume_fraction, strip_orientation_from_def, CargoMassSource, Catalog, BALLAST, BURNER,
    CORE, ENGINE, ENVELOPE, FIN, GYRO, HATCH, HULL_PLATES, MOTOR, PROPELLER, PUMP, ROTOR, WHEEL,
    WING,
};
pub use catch::catches;
pub use deploy::Kit;
pub use dock::{Docked, Mouth, Trade};
pub use fleet::{Fleet, Lost};
pub use gather::{Stop, MOST};
pub use gauge::Gauge;
pub use heading::Heading;
pub use helm::{coarse, HelmAsk, HelmTell, MOST_TURNS};
pub use hull::{dry_cells, DryMap};
pub use lead::Scene;
pub use loose::{CollapseBody, CollapseImpact, LOOSE_CELLS, LOOSE_MOST};
pub use mirror::Playback;
pub use moving::{Gear, Moving};
pub use note::{decode_note, extract_hydro, HydroNote, VehicleNote, NOTE_VERSION};
pub use park::{Cleared, Parked, Stuck};
pub use pocket::{pocket, pocketed, PINNED};
pub use run::Outcome;
pub use seen::{
    ArmorDeltaView, BlockUpdate, DeckEdit, Loading, RiderView, SpaceFallView, VehicleAsk,
    VehicleBlocks, VehicleFrame, VehicleView,
};
pub use sync::{BlockLog, Have, Room, MOST_CHANGES, PAGE_CELLS, REPLY_RUNS};
pub use telemetry::TelemetryView;
// 宿主接线要用到的上下游类型。
pub use mw_armor::shell::{ShellImpact, ShellKind};
pub use mw_armor::{ArmorBudgetConfig, ArmorState, CellDamage, SeamId};
pub use mw_physics::{
    AtmosphereProfile, DimensionId, FrameSample, GravitySample, MediumField, MediumSample,
    MediumTable, PhysicsError, UniformGravity, UniformMedium, FIXED_DT, PHYSICS_HZ,
};
pub use mw_space_store::{Moved, Place, SpaceKey, Spaces};
pub use mw_vehicle::{
    BallastControl, BallastStatus, Controls, DeckContactReport, ForceCenter, OriginAndCenter,
    PhysicalCenters, RingDeck, Status, Tune, VehicleTelemetry,
};
