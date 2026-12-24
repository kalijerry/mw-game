//! 从 `block_table` 拆出：`stacked`、`spec`、`collision_boxes` 等。

use super::*;

impl BlockTable {
    /// 半砖叠整格，规则同单机；编号按名称对回存档方块表。
    pub(in super::super) fn stacked(
        &self,
        under: BlockId,
        face: u8,
        block: BlockId,
    ) -> Option<BlockId> {
        let reference = reference().ok()?;
        let known = |id: BlockId| reference.lookup(self.names.get(id.0 as usize)?);
        let face = *mw_world::Face::ALL.get(usize::from(face))?;
        let full = mw_world::merge_slab(reference, known(under)?, face, known(block)?)?;
        self.ids.get(&reference.def(full)?.name).copied()
    }

    pub(in super::super) fn spec(&self, block: BlockId) -> Option<BreakSpec> {
        self.specs.get(block.0 as usize)?.clone()
    }

    /// 阻挡身体的盒子，单位 1/32 格；空气、水、草、火把与打开的门没有盒子。
    pub(in super::super) fn collision_boxes(&self, block: BlockId) -> &[Aabb] {
        self.boxes.get(block.0 as usize).map_or(&[], Vec::as_slice)
    }

    /// 某一格在当前邻居环境下阻挡身体的盒子，规则同单机（`mw_world::walk::walk_boxes`）。
    pub(in crate::authority) fn walk_boxes(
        &self,
        world: &dyn mw_world::BlockAccess,
        pos: mw_world::BlockPos,
    ) -> WalkBoxes {
        let Some(id) = world.block(pos) else {
            return WalkBoxes::Empty;
        };
        if self.passable(id) || !self.is_solid(id) {
            return WalkBoxes::Empty;
        }
        self.walk.boxes(world, pos, id)
    }

    /// `pos` 属于有外形的整机时，这一格从格底往上挡到多高，毫米；其他方块返回 `None`。
    pub(in crate::authority) fn hull_top(
        &self,
        world: &dyn mw_world::BlockAccess,
        pos: mw_world::BlockPos,
    ) -> Option<i32> {
        self.walk.hull_top(world, pos)
    }

    /// 挡视线的盒子。
    pub(in super::super) fn sight_boxes(&self, block: BlockId) -> &[Aabb] {
        self.sight.get(block.0 as usize).map_or(&[], Vec::as_slice)
    }

    /// `pos` 那一格挡视线的盒子：整机按真实外形，其余同 [`Self::sight_boxes`]。
    pub(in super::super) fn sight_at(
        &self,
        world: &dyn mw_world::BlockAccess,
        pos: mw_world::BlockPos,
    ) -> Vec<Aabb> {
        let plain = || world.block(pos).map(|b| self.sight_boxes(b).to_vec());
        mw_world::hull_sight(world, &self.walk, pos)
            .or_else(plain)
            .unwrap_or_default()
    }

    /// 身体能否站进这一格：空气，以及开着的门帘、导线、门铃与实用薄板（贴边或贴地的薄件）。
    pub(in super::super) fn passable(&self, block: BlockId) -> bool {
        block == AIR
            || self
                .names
                .get(block.0 as usize)
                .is_some_and(|n| mw_mod_blocks::passable(n))
    }

    pub(in super::super) fn is_solid(&self, block: BlockId) -> bool {
        self.solid.get(block.0 as usize).copied().unwrap_or(false)
    }

    pub(in super::super) fn is_selectable(&self, block: BlockId) -> bool {
        self.selectable
            .get(block.0 as usize)
            .copied()
            .unwrap_or(false)
    }

    pub(in super::super) fn is_replaceable(&self, block: BlockId) -> bool {
        self.replaceable
            .get(block.0 as usize)
            .copied()
            .unwrap_or(false)
    }

    pub(in super::super) fn is_liquid(&self, block: BlockId) -> bool {
        self.liquid.get(block.0 as usize).copied().unwrap_or(false)
    }
}
