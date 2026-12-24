//! 野生动物表与出没规则：有哪些野生动物、体型步速、打倒掉什么、住在哪些生态、哪一列区块刷一群。
//!
//! 只有数据和纯函数，不读世界、不生成生物；宿主（`mw-mod-husbandry`）负责落地。
//! 走动、浮水和受惊逃跑沿用 `mw_behavior`，这里只给参数。
//! 加一种动物只在 `data/` 里加一条记录，再跑 `tools/gen_default_pack.py`。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod site;
mod species;

pub use site::{biome_at, herd_at, is_natural_ground, on_surface, roll};
pub use species::{animal, animals, Animal};
