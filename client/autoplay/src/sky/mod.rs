//! 空岛版的来源：岛上只有树、泥土、草和一池水，别的矿物从刷石机和筛子来。

mod grove;
mod tap;

use crate::know::{Book, How, Way};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockRegistry};

/// 岛上现成能挖的方块。
const ISLAND: [&str; 3] = ["base:leaves", "base:dirt", "base:grass"];
/// 刷石机两秒一块。
const TAP_SECS: f64 = 2.0;
/// 原木算上补种和等它长。
const LOG_SECS: f64 = 30.0;
/// 树叶掉树苗是碰运气的，按敲这么久估。
const SAPLING_SECS: f64 = 20.0;

impl Book {
    /// 换成空岛的来源表：去掉岛上没有的挖掘做法，补上刷石机、树苗和筛子的副产。
    pub(crate) fn island(
        &mut self,
        game: &VoxelGame,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
    ) {
        let blocks = game.registry();
        self.keep(|w| match w.how {
            How::Dig(id, _) => blocks.def(id).is_some_and(|d| ISLAND.contains(&d.name.as_str())),
            _ => true,
        });
        if let Some(leaves) = (0..blocks.len())
            .map(|i| BlockId(i as u32))
            .find(|&id| blocks.def(id).is_some_and(|d| d.name == "base:leaves"))
        {
            let how = How::Dig(leaves, None);
            self.add("sapling_oak", Way::bare(how, 1, SAPLING_SECS));
        }
        self.add("log", Way::bare(How::Grove, 1, LOG_SECS));
        self.add("cobble", Way::bare(How::Tap, 1, TAP_SECS));
        for r in recipes.all() {
            let inputs: Vec<(String, u32)> = r
                .ingredients()
                .iter()
                .map(|s| (items.get(s.item).key.clone(), s.count))
                .collect();
            for extra in recipes.extras(&r.id) {
                let way = Way {
                    how: How::Machine(r.station.clone(), r.id.clone()),
                    inputs: inputs.clone(),
                    out: extra.count,
                    secs: match r.kind {
                        mw_items::Kind::Process { time_ms, .. } => f64::from(time_ms) / 1000.0,
                        _ => 1.0,
                    },
                };
                self.add(&items.get(extra.item).key, way);
            }
        }
        self.price(items);
    }
}
