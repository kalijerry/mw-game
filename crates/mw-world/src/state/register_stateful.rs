//! 从 `state` 拆出：`register_stateful`、`placement_index`、`merge_slab` 等。

use super::*;

/// 放置时族内应选的变体序号。
pub fn placement_index(kind: StateKind, p: &Placement) -> u8 {
    let front = yaw_index(p.horizontal.opposite());
    let upper = match p.hit_face {
        Face::NegY => true,
        Face::PosY => false,
        _ => p.hit_y >= 0.5,
    };
    match kind {
        StateKind::Facing4 => front,
        StateKind::Facing6 => match p.vertical {
            Some(Face::NegY) => 4,
            Some(Face::PosY) => 5,
            _ => front,
        },
        StateKind::Axis => match p.hit_face {
            Face::PosX | Face::NegX => 1,
            Face::PosZ | Face::NegZ => 2,
            _ => 0,
        },
        StateKind::Slab => upper as u8,
        StateKind::Stairs => (upper as u8) * 4 + yaw_index(p.horizontal),
        StateKind::Mounted => crate::mount::index(p),
        StateKind::Hanging => u8::from(p.hit_face == Face::NegY),
    }
}

/// 点在已有半砖的朝向面上继续放同种半砖时，两块叠成整格。返回叠成后的方块。
pub fn merge_slab(
    registry: &dyn BlockRegistry,
    existing: BlockId,
    hit_face: Face,
    placing: BlockId,
) -> Option<BlockId> {
    stack_states(
        registry.state(existing)?,
        hit_face,
        registry.state(placing)?,
    )
}

/// 同 [`merge_slab`]，直接给两块的状态族位置；没有注册表的宿主用。
pub fn stack_states(e: StateInfo, hit_face: Face, p: StateInfo) -> Option<BlockId> {
    if e.kind != StateKind::Slab || p.kind != StateKind::Slab || e.first != p.first {
        return None;
    }
    let joins =
        (e.index == 0 && hit_face == Face::PosY) || (e.index == 1 && hit_face == Face::NegY);
    joins.then(|| BlockId(e.first.0 + 2))
}

impl Registry {
    /// 登记一族状态变体，返回第一个变体的编号。
    /// 变体 0 沿用 `base` 的名称，其余为 `名称:标签`。`base` 的纹理按变体 0 的朝向给出，
    /// 前面是 -z 面；半砖与楼梯的形状由族决定。
    pub fn register_stateful(
        &mut self,
        base: BlockDef,
        kind: StateKind,
    ) -> Result<BlockId, String> {
        let faces = base.textures;
        self.register_stateful_textured(base, kind, |i| textures(kind, faces, i))
    }

    /// 同 [`Registry::register_stateful`]，但每个变体的六面纹理槽由 `faces(变体下标)` 给出。
    /// 给贴图有走向的方块用：槽只换面不转图，转过的图案要占自己的槽。
    pub fn register_stateful_textured(
        &mut self,
        base: BlockDef,
        kind: StateKind,
        faces: impl Fn(u8) -> [u32; 6],
    ) -> Result<BlockId, String> {
        let first = BlockId(u32::try_from(self.len()).map_err(|_| "方块编号已用尽".to_string())?);
        for i in 0..kind.variants() {
            let mut def = base.clone();
            if i > 0 {
                def.name = crate::mount::variant_name(kind, &base.name, kind.labels()[i as usize]);
            }
            def.textures = faces(i);
            match kind {
                StateKind::Slab if i == 2 => def.shape = Shape::Full,
                StateKind::Slab => {
                    let (lo, hi) = if i == 0 { (0, 16) } else { (16, 32) };
                    def.shape = self.intern_shape(vec![Aabb::new([0, lo, 0], [32, hi, 32])]);
                    def.opaque = false;
                }
                StateKind::Stairs => {
                    def.shape = self.intern_shape(stair_boxes(i));
                    def.opaque = false;
                }
                _ => {}
            }
            def.state = Some(StateInfo {
                first,
                kind,
                index: i,
            });
            let id = self.register(def)?;
            debug_assert_eq!(id.0, first.0 + i as u32);
        }
        Ok(first)
    }
}
