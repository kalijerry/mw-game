//! 通用含水伴生流体表：在不改变方块编号与既有 `MWCH` v3 区块编码的前提下，
//! 允许非满格及特定可含水方块与水源共存。
//!
//! 按区块用 `Arc<BTreeMap<u16, FluidInfo>>` 存放（键为区块内线性下标），快照只复制指针，
//! 并提供独立且确定性的字节编码 `MWWL` v1 供存档层按需持久化。

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::block::{BlockDef, BlockRegistry};
use crate::coords::{BlockPos, ChunkPos, Face};
use crate::fluid_def::{FluidClass, FluidInfo};
use crate::state::{Shape, StateKind};
use crate::world::{BlockAccess, World};

/// 一个区块里的含水伴生流体表：键是区块内线性下标（`0..4096`），值是流体类别与液位。
pub type ChunkWaterlog = Arc<BTreeMap<u16, FluidInfo>>;

pub use crate::waterlog_codec::{decode_chunk_waterlog, encode_chunk_waterlog};

/// 可在整格定义下仍允许含水的方块名称词干（按 `:`、`_` 切词精确匹配）。
const FULL_WATERLOG_TOKENS: [&str; 15] = [
    "leaves",
    "scaffold",
    "chest",
    "sign",
    "rail",
    "chain",
    "lantern",
    "bell",
    "campfire",
    "coral",
    "stalactite",
    "icicle",
    "hatch",
    "trapdoor",
    "ladder",
];

/// 按 `:` 和 `_` 切分后的词元是否包含已知可含水词干。
fn has_waterlog_token(name: &str) -> bool {
    let body = name.split_once(':').map_or(name, |(_, rest)| rest);
    body.split('_')
        .any(|tok| FULL_WATERLOG_TOKENS.contains(&tok) || tok == "dripstone")
}

/// 判断方块定义默认是否允许含水。
///
/// 规则：
/// - 空气、不可见方块、本身已是流体（含水草）的方块不可含水；
/// - 叠成整格的双层半砖（`Slab` 序号 2）不可含水；
/// - 非不透明的盒子/多盒/交叉面片形状（半砖、楼梯、栅栏、墙、活板门、梯子、灯笼、栏杆、玻璃板、铁链、珊瑚等）均可含水；
/// - 整格方块仅在非不透明或匹配指定词干（`leaves`、`chest` 等，不含 `plant_wall`、`stone`、`glass`、`ice`）时可含水。
pub fn is_waterloggable_def(def: &BlockDef) -> bool {
    if !def.visible || def.fluid.is_some() {
        return false;
    }
    if def
        .state
        .is_some_and(|s| s.kind == StateKind::Slab && s.index == 2)
    {
        return false;
    }
    match def.shape {
        Shape::Boxes(_) | Shape::Parts(_) | Shape::Cross(_) => !def.opaque,
        Shape::Full => {
            if !has_waterlog_token(&def.name) {
                return false;
            }
            !def.opaque || is_opaque_exempt_name(&def.name)
        }
    }
}

fn is_opaque_exempt_name(name: &str) -> bool {
    let body = name.split_once(':').map_or(name, |(_, rest)| rest);
    body.split('_')
        .any(|tok| matches!(tok, "chest" | "leaves" | "scaffold"))
}

pub(crate) fn lookup(map: Option<&ChunkWaterlog>, pos: BlockPos) -> Option<FluidInfo> {
    map.and_then(|m| m.get(&(pos.local().index() as u16)).copied())
}

/// 查询 `pos` 处生效的流体：优先读取方块自身流体，其次读取伴生含水表。
pub(crate) fn fluid_at_cell(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    pos: BlockPos,
) -> Option<FluidInfo> {
    let id = world.block(pos)?;
    registry.fluid(id).or_else(|| world.waterlog(pos))
}

/// 方向偏移向量对应的面；非单位正交向量返回 `None`。
pub(crate) fn face_for_dir(dir: [i32; 3]) -> Option<Face> {
    match dir {
        [1, 0, 0] => Some(Face::PosX),
        [-1, 0, 0] => Some(Face::NegX),
        [0, 1, 0] => Some(Face::PosY),
        [0, -1, 0] => Some(Face::NegY),
        [0, 0, 1] => Some(Face::PosZ),
        [0, 0, -1] => Some(Face::NegZ),
        _ => None,
    }
}

/// 流体能否从 `from` 沿 `dir` 方向流出。
///
/// 普通流体格总是可以；含水伴生格朝自身整面遮挡的方向（如半砖底/顶面、楼梯实心底面）不向外漏水。
pub(crate) fn fluid_passes(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    from: BlockPos,
    dir: [i32; 3],
) -> bool {
    if world.waterlog(from).is_none() {
        return true;
    }
    let Some(face) = face_for_dir(dir) else {
        return true;
    };
    let Some(id) = world.block(from) else {
        return false;
    };
    !registry.face_occludes(id, face)
}

/// 判定是否为可触发自动含水的水类源方块。
pub(crate) fn water_source_of(
    registry: &dyn BlockRegistry,
    id: crate::block::BlockId,
) -> Option<FluidInfo> {
    let info = registry.fluid(id)?;
    if !info.is_source() {
        return None;
    }
    let is_water = registry
        .fluid_kind(info.kind)
        .is_some_and(|k| k.class == FluidClass::Water);
    is_water.then_some(info)
}

impl World {
    /// 直接设置或清除某格的含水伴生流体（用于读档与测试），并标记邻近网格与光照重算。
    pub fn set_waterlog(&mut self, pos: BlockPos, fluid: Option<FluidInfo>) {
        if !self.is_loaded(pos.chunk()) {
            return;
        }
        let cp = pos.chunk();
        let prev = lookup(self.waterlog.get(&cp), pos);
        if prev == fluid {
            return;
        }
        let index = pos.local().index() as u16;
        match fluid {
            Some(info) => {
                let entry = self.waterlog.entry(cp).or_default();
                Arc::make_mut(entry).insert(index, info);
            }
            None => {
                if let Some(entry) = self.waterlog.get_mut(&cp) {
                    Arc::make_mut(entry).remove(&index);
                    if entry.is_empty() {
                        self.waterlog.remove(&cp);
                    }
                }
            }
        }
        self.mark_dirty_around(pos);
        // 丢弃该区块的增量光照基线，确保下次泛洪精确重算衰减与发光。
        self.lit.remove(&cp);
        self.light_dirty.insert(cp);
        self.bump_light_revision(cp);
        self.modified.insert(cp);
    }

    /// 按注册表校验后设置或清除含水状态；校验失败或区块未加载时返回 `false`。
    pub fn set_waterlog_with(
        &mut self,
        pos: BlockPos,
        fluid: Option<FluidInfo>,
        registry: &dyn BlockRegistry,
    ) -> bool {
        let Some(cur) = self.block(pos) else {
            return false;
        };
        if let Some(info) = fluid {
            if !registry.can_waterlog(cur, info) {
                return false;
            }
        }
        self.set_waterlog(pos, fluid);
        true
    }

    /// 写入整块区块的含水表（读档恢复用）；空表时移除记录。
    pub fn set_waterlog_chunk(&mut self, pos: ChunkPos, data: ChunkWaterlog) {
        if !self.is_loaded(pos) {
            return;
        }
        if data.is_empty() {
            self.waterlog.remove(&pos);
        } else {
            self.waterlog.insert(pos, data);
        }
        self.dirty.insert(pos);
        for n in pos.neighbors26() {
            if self.chunks.contains_key(&n) {
                self.dirty.insert(n);
            }
        }
        self.lit.remove(&pos);
        self.light_dirty.insert(pos);
        self.bump_light_revision(pos);
    }

    /// 读取区块内全部含水格坐标与流体信息，按线性下标升序排列。
    pub fn waterlogged_positions(&self, chunk: ChunkPos) -> Vec<(BlockPos, FluidInfo)> {
        let Some(map) = self.waterlog.get(&chunk) else {
            return Vec::new();
        };
        let origin = chunk.origin();
        map.iter()
            .map(|(&lin, &info)| {
                let lp = crate::coords::LocalPos::from_index(usize::from(lin));
                let pos = origin.offset([i32::from(lp.x), i32::from(lp.y), i32::from(lp.z)]);
                (pos, info)
            })
            .collect()
    }

    /// 仅当新旧方块与含水状态均为普通空气/不改动时避免额外查表；供 `set_block_with` 调用。
    pub(crate) fn clear_waterlog_raw(&mut self, pos: BlockPos) {
        let cp = pos.chunk();
        if let Some(entry) = self.waterlog.get_mut(&cp) {
            let index = pos.local().index() as u16;
            if entry.contains_key(&index) {
                Arc::make_mut(entry).remove(&index);
                if entry.is_empty() {
                    self.waterlog.remove(&cp);
                }
                self.lit.remove(&cp);
            }
        }
    }

    pub(crate) fn set_waterlog_raw(&mut self, pos: BlockPos, fluid: FluidInfo) {
        let cp = pos.chunk();
        let entry = self.waterlog.entry(cp).or_default();
        Arc::make_mut(entry).insert(pos.local().index() as u16, fluid);
        self.lit.remove(&cp);
    }
}
