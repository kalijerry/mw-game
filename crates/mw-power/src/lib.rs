//! 确定性电网：拓扑、分配和结算。
//!
//! Deterministic power grid: topology, allocation and settlement layers.
//!
//! Power is whole units per second and energy is milliunits, so one millisecond at
//! one unit per second is exactly one milliunit. No remainder is ever dropped.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod alloc;
pub mod bottleneck;
mod client;
mod components;
pub mod convert;
pub mod cooling;
mod forest;
mod grid;
pub mod hysteresis;
pub mod hysteresis_codec;
pub mod inverter;
mod mesh;
pub mod overload;
pub mod power_materials;
pub mod power_misc;
pub mod power_misc_later;
pub mod power_readme;
mod regional_loop;
mod regions;
pub mod restart;
mod route;
mod scheduled;
mod shared;
mod solve;
mod star;
mod supplies;
mod topology;
mod types;
pub mod wireless_link;

pub use alloc::{
    AllocInput, Allocation, Allocator, FlowAllocator, GreedyAllocator, LoadResult, Wait,
};
pub use client::PowerClient;
pub use grid::{FuelWindow, Grid, SourceIndex};
pub use mesh::Ring;
pub use regional_loop::RegionalLoop;
pub use regions::RegionalGrid;
pub use scheduled::{ScheduledFlow, StarDispatch, SteadyFlow};
pub use star::PageExecutor;
pub use topology::{build_topology, Topology};
pub use types::*;
