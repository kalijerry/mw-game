//! 宿主的方块规则表：存档只记名称与编号，破坏规格与实心与否按名称对齐到完整方块注册表。
//!
//! 完整注册表由地形调色板与基础方块、木门、床登记而成，只作名称到定义的查表来源；
//! 存档方块表里没有对应定义的名称（例如其他玩法包的方块）不可破坏，按实心处理。

use anyhow::Result;
use mw_items::ItemRegistry;
use mw_mod_terrain::{break_spec_from, BreakSpec};
use mw_world::state::Aabb;
use mw_world::{BlockId, BlockRegistry, Body, AIR};
use std::collections::BTreeMap;

mod bodies;
mod packs;
mod physical;
mod reference;
mod ring;
mod shapes;
mod sight;
mod tread;
mod walk;
mod wrench;
pub(super) use bodies::learn_bodies;
pub(super) use packs::{learn_facings, packs, warm_packs};
use physical::physical;
pub(super) use reference::{build_reference, reference, register_tail_blocks};
use shapes::partial_boxes;
use sight::{is_selectable, unregistered_sight};
pub(in crate::authority) use walk::{WalkBoxes, WalkDefs};
mod stacked;

/// 染色的库网线缆不是单独的物品，掉落按没染色的名字查。
fn undyed(name: &str) -> &str {
    let base = ["vault_line_light", "vault_line_trunk"];
    base.iter()
        .find_map(|b| {
            let at = name.find(b)? + b.len();
            name[at..].starts_with('_').then(|| &name[..at])
        })
        .unwrap_or(name)
}

/// 按编号索引的规则表。
pub(super) struct BlockTable {
    ids: BTreeMap<String, BlockId>,
    names: Vec<String>,
    specs: Vec<Option<BreakSpec>>,
    solid: Vec<bool>,
    selectable: Vec<bool>,
    replaceable: Vec<bool>,
    liquid: Vec<bool>,
    fluids: Vec<Option<mw_world::FluidInfo>>,
    boxes: Vec<Vec<Aabb>>,
    walk: WalkDefs,
    sight: Vec<Vec<Aabb>>,
    submerged: Vec<Option<BlockId>>,
    bodies: Vec<Option<Body>>,
    ring: ring::RingRules,
    /// 本局版本的保苗规则，装配时按清单设。
    pub(super) sapling_floor: bool,
    /// 生物按格认路时整格看是什么。
    treads: Vec<mw_behavior::Cell>,
}

impl BlockTable {
    /// `names` 是存档方块表（下标即编号，0 为空气），`items` 决定破坏掉落的物品名。
    pub(super) fn build(names: &[String], items: &ItemRegistry) -> Result<Self> {
        let reference = reference()?;
        let mut table = Self {
            ids: BTreeMap::new(),
            names: names.to_vec(),
            specs: Vec::with_capacity(names.len()),
            solid: Vec::with_capacity(names.len()),
            selectable: Vec::with_capacity(names.len()),
            replaceable: Vec::with_capacity(names.len()),
            liquid: Vec::with_capacity(names.len()),
            fluids: Vec::with_capacity(names.len()),
            boxes: Vec::with_capacity(names.len()),
            walk: WalkDefs::with_capacity(names.len()),
            sight: Vec::with_capacity(names.len()),
            submerged: Vec::new(),
            bodies: Vec::with_capacity(names.len()),
            ring: Default::default(),
            sapling_floor: false,
            treads: Vec::with_capacity(names.len()),
        };
        for (i, name) in names.iter().enumerate() {
            table.ids.entry(name.clone()).or_insert(BlockId(i as u32));
            table.treads.push(tread::tread(reference, i, name));
            let known = reference.lookup(name);
            let spec = known.and_then(|id| {
                break_spec_from(reference, id, |b| {
                    // 床和梯子的朝向变体（`:east` 等）拆了掉本体物品。
                    let family = reference.state(id).and_then(|s| reference.def(s.first));
                    let drop = mw_sandbox::mapping::drop_for_block(items, undyed(b));
                    drop.or_else(|| mw_sandbox::mapping::drop_for_block(items, &family?.name))
                })
            });
            table.specs.push(spec);
            table
                .bodies
                .push(known.and_then(|id| reference.body(id).cloned()));
            let small = mw_mod_blocks::is_small(name);
            let door = mw_mod_blocks::door_boxes(name);
            table.sight.push(match known {
                _ if door.is_some() => door.clone().unwrap_or_default(),
                _ if i == AIR.0 as usize || small => Vec::new(),
                Some(id) => mw_world::sight_boxes(reference, id),
                None => vec![unregistered_sight(name)],
            });
            let found = physical(i, name)?;
            let is_solid = found.solid;
            table.solid.push(is_solid);
            table.selectable.push(found.selectable);
            table.replaceable.push(found.replaceable);
            table.liquid.push(found.liquid);
            table.fluids.push(known.and_then(|id| reference.fluid(id)));
            if !is_solid && door.is_none() {
                table.sight[i] = Vec::new();
            }
            let boxes = match known {
                _ if door.is_some() => door.unwrap_or_default(),
                _ if i == AIR.0 as usize => Vec::new(),
                _ if !is_solid => Vec::new(),
                // 不满一格的按清单（和单机看到的外形一致），其余按登记或整格。
                _ if partial_boxes(name).is_some() => {
                    partial_boxes(name).unwrap_or_default().to_vec()
                }
                Some(id) => reference.collision_boxes(id).to_vec(),
                None => vec![Aabb::FULL],
            };
            // 栅栏与关着的栅栏门高一格半，跳不过去；规则同单机（`mw_world::walk`）。
            table.walk.push(name, is_solid, &boxes);
            table.walk.wear(known.and_then(|id| reference.def(id)));
            table.boxes.push(if mw_world::walk::is_barrier(name) {
                boxes
                    .into_iter()
                    .map(mw_world::walk::raise_barrier)
                    .collect()
            } else {
                boxes
            });
        }
        // 水方块可能排在含水方块后面，名称表收齐后再对编号。
        table.submerged = names
            .iter()
            .map(|name| {
                let water = reference.submerged_in(reference.lookup(name)?)?;
                table.ids.get(&reference.def(water)?.name).copied()
            })
            .collect();
        Ok(table)
    }

    pub(super) fn body(&self, block: BlockId) -> Option<Body> {
        self.bodies.get(block.0 as usize).cloned().flatten()
    }

    pub(super) fn submerged_in(&self, block: BlockId) -> Option<BlockId> {
        self.submerged.get(block.0 as usize).copied().flatten()
    }

    pub(super) fn fluid(&self, block: BlockId) -> Option<mw_world::FluidInfo> {
        self.fluids.get(block.0 as usize).copied().flatten()
    }

    pub(super) fn len(&self) -> usize {
        self.names.len()
    }

    /// 用宿主已知的规则覆盖某个名称的破坏规格与实心属性，名称不在存档方块表里则忽略。
    #[cfg_attr(not(any(feature = "farm", feature = "husbandry")), allow(dead_code))]
    pub(super) fn override_block(&mut self, name: &str, spec: BreakSpec, solid: bool) {
        if let Some(id) = self.ids.get(name).copied() {
            self.specs[id.0 as usize] = Some(spec);
            self.solid[id.0 as usize] = solid;
            if id != AIR {
                self.selectable[id.0 as usize] = true;
            }
            if solid {
                self.replaceable[id.0 as usize] = false;
            } else {
                self.sight[id.0 as usize] = Vec::new();
            }
            let keep = solid
                && (partial_boxes(name).is_some() || mw_mod_blocks::door_boxes(name).is_some());
            if !keep {
                self.boxes[id.0 as usize] = if solid { vec![Aabb::FULL] } else { Vec::new() };
            }
            self.walk.set_override(id, solid, keep);
        }
    }

    pub(super) fn name(&self, block: BlockId) -> Option<&str> {
        self.names.get(block.0 as usize).map(String::as_str)
    }

    pub(super) fn id(&self, name: &str) -> Option<BlockId> {
        self.ids.get(name).copied()
    }

    /// 手持方块 `block` 按命中面与放置环境编码选出的状态族变体，规则同单机（`mw_world::placed_variant`）。
    /// 变体按名称对回存档方块表；存档里没有这个变体、或编码不合法时返回 `None`，整条放置被拒。
    /// 不属于状态族的方块、或编码为 [`mw_world::LOOK_NONE`] 时原样返回。
    pub(super) fn placed(&self, block: BlockId, face: u8, look: u8) -> Option<BlockId> {
        if look == mw_world::LOOK_NONE {
            return Some(block);
        }
        let name = self.names.get(block.0 as usize)?;
        let reference = packs().ok()?;
        let known = reference.lookup(name);
        let state = known.and_then(|id| reference.state(id));
        let picked = mw_world::placed_variant(state, known.unwrap_or(block), face, look)?;
        if state.is_none() {
            return Some(block);
        }
        self.ids.get(&reference.def(picked)?.name).copied()
    }
}

#[cfg(test)]
mod body_tests;
#[cfg(test)]
mod door_tests;
#[cfg(test)]
mod sight_tests;
#[cfg(test)]
mod tests;
