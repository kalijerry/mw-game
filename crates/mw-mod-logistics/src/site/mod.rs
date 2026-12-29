//! 沙盒区块与工厂之间的机器端点、管网扫描、标签和箱罐存储。
mod buffers;
mod chest_access;
pub(crate) mod chest_kinds;
mod conduits;
mod conduits_save;
pub(crate) mod containers;
mod containers_access;
mod containers_save;
mod conveyor;
mod covers;
mod endpoint;
mod feeder;
#[cfg(test)]
mod feeder_tests;
mod fluid_pipes;
mod inline;
mod intact;
mod moves;
mod nets;
mod pipes;
#[cfg(test)]
mod rescan_tests;
pub(crate) mod tanks;
mod tanks_save;
mod track;
mod transit;

pub use buffers::Buffers;
pub use conduits::{Conduits, LabelerAction};
pub use containers::{ChestAccess, Containers, DeviceOpen};
pub use conveyor::{Conveyor, Survey};
pub use covers::{
    CoverCfg, CoverError, CoverLinks, Covers, FaceKey, MeterMode, SignalSource, FACES,
};
pub use endpoint::{open_device, open_store};
pub use feeder::Feeders;
pub use fluid_pipes::{FlowPlace, FluidPipes};
pub use inline::{Inline, InlineCfg, InlineKind, RecipeInputs};
pub use moves::Moves;
/// 调度网的模块与扩位件规则，设置调度节点时用。
pub use mw_pathfind::logistics_routed_pipes::Module;
pub use mw_pathfind::logistics_routed_pipes_later::{
    Failure, Plug, WideNode, BASE_SLOTS, SLOT_KITS_MAX,
};
pub use pipes::{
    CargoPlace, FilterError, NodeCargo, Pipes, RouteError, RouteReport, ENTRY_SLOT, MAX_EXITS,
    MAX_ITEMS,
};
/// 传输节点最多装的提速件数。
pub const MAX_KITS: u8 = mw_logistics::logistics_transfer_nodes::BOOST_MAX;
pub use tanks::{Cell, Tanks, COLUMN_MAX};
