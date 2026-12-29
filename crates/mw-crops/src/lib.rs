//! 农田与温室的确定性规则。
//!
//! Deterministic, world-independent field and greenhouse rules.
//! Advance to an input change with the old values before applying new ones.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
mod atlas;
pub mod bio_cls_comb_later;
pub mod bio_cls_crop_later;
pub mod bio_cls_machine_later;
pub mod bio_cls_module_later;
pub mod bio_cls_rule_later;
pub mod bio_cls_seed_later;
pub mod bio_cls_tool_later;
pub mod bio_crop_crossing;
pub mod bio_greenhouse_array;
pub mod bio_misc;
pub mod bio_misc_later;
pub mod bio_themed_species;
pub mod bio_wild_flora;
mod codec;
mod cross;
mod greenhouse;
mod growth;
pub mod plant;
mod plot;
mod rotation;
mod table;
mod traits;
mod wild;

pub use atlas::*;
pub use cross::*;
pub use greenhouse::*;
pub use plant::*;
pub use plot::*;
pub use rotation::*;
pub use table::*;
pub use traits::*;
pub use wild::*;
