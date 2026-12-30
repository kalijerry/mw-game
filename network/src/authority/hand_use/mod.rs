//! 服务端手持物对方块右键的几种玩法：舀水倒水、抽屉加深件、篝火认矿、砂床浇铸、万象仪、六厅引路图和门路重连器。
//! 规则都在共享包里，这里只做联机一侧的核对与提交。

pub(super) mod assay;
pub(super) mod base_farming;
pub(super) mod brewing;
mod brewing_save;
pub(super) mod bucket;
pub(super) mod campfire;
pub(super) mod campfire_cook;
mod campfire_cook_save;
pub(super) mod camping;
#[cfg(test)]
mod camping_tests;
pub(super) mod cartography;
pub(super) mod casting;
pub(super) mod cauldron;
mod cauldron_drip;
mod cauldron_save;
pub(super) mod deposit_extractor;
pub(super) mod drawer;
pub(super) mod fishing_save;
pub(super) mod gate_book;
#[cfg(test)]
mod gate_book_tests;
pub(super) mod grindstone;
pub(super) mod omni;
pub(super) mod post;
pub(super) mod realm_map;
#[cfg(test)]
mod realm_map_tests;
pub(super) mod realm_relink;
mod realm_relink_save;
#[cfg(test)]
mod realm_relink_tests;
pub(super) mod realm_trophy;
#[cfg(test)]
mod realm_trophy_tests;
pub(super) mod ruin_door;
pub(super) mod spawn_egg;
#[cfg(test)]
mod spawn_egg_complete_tests;
#[cfg(test)]
mod spawn_egg_tests;
pub(super) mod wrench;
