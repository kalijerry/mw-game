//! 世界里生成的东西写明长在哪：分布取自生成器的表，门槛取自本局方块表。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::source::Habitat;
use mw_items::{ItemId, ToolKind};
use mw_sandbox::mapping::item_for_block;
use mw_world::{BlockRegistry, Registry};
use mw_worldgen::climate::Biome;
use mw_worldgen::habitat::{deposits, overworld, surface, OreProfile, Zone};
use mw_worldgen::{Palette, WorldGen};

use super::{note, Book};

/// 超过这么多生态就改写“除了哪些”。
const LIST_AT_MOST: usize = 9;

pub(super) fn add(b: &mut Book<'_>) {
    let Ok(blocks) = crate::default_blocks() else {
        return;
    };
    home(b, &blocks);
    outer(b, &blocks);
}

fn home(b: &mut Book<'_>, blocks: &Registry) {
    let mut ores: BTreeMap<String, (OreProfile, Option<String>)> = BTreeMap::new();
    for (block, profile) in overworld(&rare(blocks)).unwrap_or_default() {
        let Some(item) = item_for_block(b.items, &block) else {
            continue;
        };
        let entry = ores.entry(item).or_default();
        entry.0.merge(&profile);
        entry.1 = entry.1.take().or_else(|| tool(b, blocks, &block));
    }
    for (item, (profile, tool)) in &ores {
        let place = if profile.outcrop {
            "ui.habitat.place.outcrop"
        } else {
            "ui.habitat.place.underground"
        };
        underground(b, item, place, profile, tool);
        b.home.insert(item.clone());
    }

    let mut grown: BTreeMap<String, (Zone, BTreeSet<Biome>, Option<String>)> = BTreeMap::new();
    for (block, growth) in surface().unwrap_or_default() {
        let Some(item) = item_for_block(b.items, &block) else {
            continue;
        };
        if ores.contains_key(&item) {
            continue;
        }
        let entry = grown
            .entry(item)
            .or_insert_with(|| (growth.zone, BTreeSet::new(), tool(b, blocks, &block)));
        entry.1.extend(growth.biomes);
    }
    for (item, (zone, biomes, tool)) in grown {
        let except = biomes.len() > LIST_AT_MOST && biomes.len() < Biome::ALL.len();
        let listed: Vec<String> = Biome::ALL
            .into_iter()
            .filter(|biome| biomes.len() < Biome::ALL.len() && biomes.contains(biome) != except)
            .map(biome_key)
            .collect();
        let habitat = Habitat {
            place: format!("ui.habitat.place.{}", zone_key(zone)),
            heights: None,
            peak: None,
            biomes: listed,
            except,
            tool,
            amount: None,
        };
        b.out.add_habitat(&item, &note("world"), habitat);
        b.home.insert(item);
    }
}

/// 三个外域只换矿床表，分布按各自的表推。
fn outer(b: &mut Book<'_>, blocks: &Registry) {
    type Make = fn(i64, Palette) -> Result<WorldGen, String>;
    let lands: [(&str, Make); 3] = [
        ("ui.habitat.place.near", mw_voyage::near_world),
        ("ui.habitat.place.far", mw_voyage::far_world),
        ("ui.habitat.place.deep", mw_voyage::deep_world),
    ];
    let mut names = Registry::new();
    let Ok(palette) = Palette::register(&mut names) else {
        return;
    };
    for (place, make) in lands {
        let Ok(world) = make(0, palette.clone()) else {
            continue;
        };
        for (block, profile) in deposits(&names, world.deposits.kinds()) {
            let Some(item) = item_for_block(b.items, &block) else {
                continue;
            };
            // 矿根之类挖不走的不写。
            if !item.starts_with("ore_") {
                continue;
            }
            let tool = tool(b, blocks, &block);
            underground(b, &item, place, &profile, &tool);
            b.outer.insert(item);
        }
    }
}

fn underground(
    b: &mut Book<'_>,
    item: &str,
    place: &str,
    profile: &OreProfile,
    tool: &Option<String>,
) {
    let habitat = Habitat {
        place: place.to_owned(),
        heights: profile.range(),
        peak: profile.peak(),
        biomes: Vec::new(),
        except: false,
        tool: tool.clone(),
        amount: Some((profile.per_column() * 1000.0).round() as u32),
    };
    b.out.add_habitat(item, &note("world"), habitat);
}

#[cfg(feature = "vault")]
fn rare(blocks: &Registry) -> Vec<(&'static str, mw_worldgen::rare_ore::RareOre)> {
    let ores = mw_vault::vault_ores(blocks).unwrap_or_default();
    mw_vault::ORE_BLOCKS.into_iter().zip(ores).collect()
}

#[cfg(not(feature = "vault"))]
fn rare(_: &Registry) -> Vec<(&'static str, mw_worldgen::rare_ore::RareOre)> {
    Vec::new()
}

/// 挖这种方块至少要用的工具：够级别的里面等级最低的那件。剪刀另有来历卡，不在这里写。
fn tool(b: &Book<'_>, blocks: &Registry, block: &str) -> Option<String> {
    let need = blocks.harvest(blocks.lookup(block)?)?;
    if need.min_tier == 0 {
        return None;
    }
    // 方块门槛和物品工具是两个同名枚举，按种类对上。
    let kind = match need.kind {
        mw_world::ToolKind::Pickaxe => ToolKind::Pickaxe,
        mw_world::ToolKind::Axe => ToolKind::Axe,
        mw_world::ToolKind::Shovel => ToolKind::Shovel,
        _ => return None,
    };
    let spec = |id: ItemId| b.items.get(id).tool;
    b.items
        .ids()
        .filter(|&id| spec(id).is_some_and(|t| t.kind == kind && t.tier >= need.min_tier))
        .min_by_key(|&id| (spec(id).map(|t| t.tier), b.items.get(id).key.len()))
        .map(|id| b.items.get(id).key.clone())
}

fn zone_key(zone: Zone) -> &'static str {
    match zone {
        Zone::Ground => "ground",
        Zone::Plant => "plant",
        Zone::Tree => "tree",
        Zone::Water => "water",
        Zone::Rock => "rock",
    }
}

fn biome_key(biome: Biome) -> String {
    format!("ui.habitat.biome.{}", format!("{biome:?}").to_lowercase())
}
