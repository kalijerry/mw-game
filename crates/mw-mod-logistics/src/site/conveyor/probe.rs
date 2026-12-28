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
    /// 那个矿根周围最多的矿，用来说清是哪种矿脉；周围挖空了为 `None`。
    pub root_ore: Option<&'static str>,
    /// 那个矿根架上批量钻机能不能出金。
    pub root_gold: bool,
    /// 各种矿石的物品键和格数，多的在前。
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
                survey.root_ore = self.vein_around(world, at.offset(o));
                survey.root_gold = self.ground.gold_root == Some(block);
            }
            if let Some(&key) = self.ground.deep.get(&block) {
                *found.entry(key).or_default() += 1;
            }
            index += 1;
        }
        survey.ores = found.into_iter().collect();
        survey.ores.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        Some(Some(survey))
    }

    /// 矿根在矿脉正中，看它周围两格里哪种矿最多。
    fn vein_around(&self, world: &World, root: BlockPos) -> Option<&'static str> {
        let mut found: BTreeMap<&'static str, u32> = BTreeMap::new();
        for dx in -2..=2 {
            for dy in -2..=2 {
                for dz in -2..=2 {
                    let block = world.block(root.offset([dx, dy, dz]));
                    if let Some(&key) = block.and_then(|b| self.ground.veins.get(&b)) {
                        *found.entry(key).or_default() += 1;
                    }
                }
            }
        }
        found
            .into_iter()
            .max_by_key(|&(_, n)| n)
            .map(|(key, _)| key)
    }
}
