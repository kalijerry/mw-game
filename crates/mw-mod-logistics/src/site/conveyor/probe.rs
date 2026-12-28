//! 探矿钻：把脚下按采石机的取样范围（五格见方、六十四层）探一遍，数出金属矿和矿根。
//!
//! 只读世界，不改方块。探到没载入的区块就停，报实际探到的层数。

use super::Conveyor;
use mw_logistics::quarry::offset;
use mw_mine::layer;
use mw_world::{BlockAccess, BlockPos, World};
use std::collections::BTreeMap;

/// 一次探矿的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Survey {
    /// 探到了地下第几层为止。
    pub layers: u32,
    /// 最浅的矿根在地下第几层；`None` 是这一柱没有矿根，只能当矿脉挖。
    pub root: Option<u32>,
    /// 各种金属矿的物品键和格数。
    pub ores: Vec<(&'static str, u32)>,
}

impl Conveyor {
    /// `at` 处的探矿钻：不是探矿钻为 `None`，没接传动为 `Some(None)`。
    pub fn probe(&self, world: &World, at: BlockPos) -> Option<Option<Survey>> {
        let set = self.read();
        if set.gear.get(&at) != Some(&super::PROBE) {
            return None;
        }
        if !set.driven.contains(&at) {
            return Some(None);
        }
        drop(set);
        let mut found: BTreeMap<&'static str, u32> = BTreeMap::new();
        let mut survey = Survey::default();
        let mut index = 0;
        while let Some(o) = offset(index) {
            let Some(block) = world.block(at.offset(o)) else {
                break;
            };
            survey.layers = layer(index) + 1;
            if survey.root.is_none() && self.ground.roots.contains(&block) {
                survey.root = Some(survey.layers);
            }
            if let Some(&key) = self.ground.deep.get(&block) {
                *found.entry(key).or_default() += 1;
            }
            index += 1;
        }
        survey.ores = found.into_iter().collect();
        Some(Some(survey))
    }
}
