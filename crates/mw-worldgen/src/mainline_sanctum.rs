//! 主世界地下终境圣所结构生成阶段：11×11 封闭圣所密室、中央 3×3 凹坑、4 座门座与南侧密封阶梯竖井。
//!
//! 所有结构按世界坐标逐格确定性判定，只写当前区块范围，跨区块生成顺序无关。
//! 几何规格与 `mw-mainline::sanctum` 严格一致：
//! - 密室包围盒：`[ax-5..=ax+5] × [ay..=ay+8] × [az-5..=az+5]`（外加 `ay-1` 防漏底层）
//! - 中央 `3×3` 空坑：`[ax-1..=ax+1] × {ay} × [az-1..=az+1]`
//! - 4 座正交未点亮门座：`(±2, 0, 0)`、`(0, 0, ±2)`

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::mainline::{
    MainlineBlocks, SanctumAnchor, SANCTUM_CHAMBER_SIZE, SANCTUM_PEDESTAL_OFFSETS,
};
use crate::terrain::SEA_LEVEL;
use mw_world::{BlockId, Coord, AIR};

/// 螺旋入口竖井内环 8 格（相对竖井中心 `(ax, az + 7)`）。
const STAIR_RING: [(Coord, Coord); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

/// 竖井中心相对锚点的 Z 偏移（紧贴南墙 `dz = +5` 外侧）。
const SHAFT_CENTER_DZ: Coord = 7;

/// 主世界终境圣所生成阶段。
#[derive(Clone, Copy, Debug)]
pub struct MainlineSanctumStage {
    anchor: SanctumAnchor,
    blocks: MainlineBlocks,
}

impl MainlineSanctumStage {
    /// 按给定锚点与注入方块槽位创建终境圣所阶段。
    pub const fn new(anchor: SanctumAnchor, blocks: MainlineBlocks) -> Self {
        Self { anchor, blocks }
    }

    /// 返回该阶段绑定的圣所锚点。
    pub const fn anchor(&self) -> SanctumAnchor {
        self.anchor
    }
}

impl Stage for MainlineSanctumStage {
    fn name(&self) -> &'static str {
        "mainline-sanctum"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let half = SANCTUM_CHAMBER_SIZE / 2;
        let ax = self.anchor.x;
        let ay = self.anchor.y;
        let az = self.anchor.z;

        let min_x = ax.saturating_sub(half);
        let max_x = ax.saturating_add(half);
        let min_z = az.saturating_sub(half);
        let max_z = az.saturating_add(SHAFT_CENTER_DZ + 2);
        let cx1 = ox.saturating_add(SIZE - 1);
        let cz1 = oz.saturating_add(SIZE - 1);
        let cy1 = oy.saturating_add(SIZE - 1);

        if cx1 < min_x || ox > max_x || cz1 < min_z || oz > max_z || cy1 < ay.saturating_sub(1) {
            return;
        }

        let shaft_z = az.saturating_add(SHAFT_CENTER_DZ);
        let surface = ctx.height.surface(ctx.seed, ax, shaft_z);
        let shaft_top = surface
            .max(SEA_LEVEL)
            .max(ay.saturating_add(9))
            .saturating_add(2);
        let brick = self.blocks.sanctum_brick_or(ctx.palette);
        let pedestal = self.blocks.sanctum_pedestal_or(ctx.palette);

        let y0 = oy.max(ay.saturating_sub(1));
        let y1 = cy1.min(shaft_top);
        if y0 > y1 {
            return;
        }

        let x0 = ox.max(min_x);
        let x1 = cx1.min(max_x);
        let z0 = oz.max(min_z);
        let z1 = cz1.min(max_z);

        for z in z0..=z1 {
            let dz = z - az;
            for y in y0..=y1 {
                let dy = y - ay;
                for x in x0..=x1 {
                    let dx = x - ax;
                    if let Some(b) = cell_block(dx, dy, dz, ay, shaft_top, brick, pedestal) {
                        chunk.set(x, y, z, b);
                    }
                }
            }
        }
    }
}

fn cell_block(
    dx: Coord,
    dy: Coord,
    dz: Coord,
    ay: Coord,
    shaft_top: Coord,
    brick: BlockId,
    pedestal: BlockId,
) -> Option<BlockId> {
    let half = SANCTUM_CHAMBER_SIZE / 2;
    // 1) 11×11 终境圣所密室（dy = -1..=8）。
    if dx.abs() <= half && dz.abs() <= half && (-1..=8).contains(&dy) {
        return Some(chamber_block(dx, dy, dz, half, brick, pedestal));
    }
    // 2) 南侧密封螺旋阶梯竖井（dx = -2..=2, dz = 6..=9；室顶上方 dy > 8 补封北壁 dz = 5）。
    let rim_dy = shaft_top - ay - 2;
    let in_shaft_z = (6..=SHAFT_CENTER_DZ + 2).contains(&dz) || (dz == half && dy > 8);
    if dx.abs() <= 2 && in_shaft_z && (-1..=rim_dy + 2).contains(&dy) {
        return shaft_block(dx, dy, dz, rim_dy, brick);
    }
    None
}

fn chamber_block(
    dx: Coord,
    dy: Coord,
    dz: Coord,
    half: Coord,
    brick: BlockId,
    pedestal: BlockId,
) -> BlockId {
    if dy == -1 || dy == 8 {
        return brick;
    }
    if dy == 0 {
        if SANCTUM_PEDESTAL_OFFSETS
            .iter()
            .any(|&[px, py, pz]| dx == px && dy == py && dz == pz)
        {
            return pedestal;
        }
        if dx.abs() <= 1 && dz.abs() <= 1 {
            return AIR;
        }
        return brick;
    }
    // 南墙中央留出 1×3 通道连接入口竖井。
    if dx == 0 && dz == half && (1..=3).contains(&dy) {
        return AIR;
    }
    if dx.abs() == half || dz.abs() == half {
        brick
    } else {
        AIR
    }
}

fn shaft_block(dx: Coord, dy: Coord, dz: Coord, rim_dy: Coord, brick: BlockId) -> Option<BlockId> {
    let sz = dz - SHAFT_CENTER_DZ;
    let is_wall = dx.abs() == 2 || sz.abs() == 2;
    if dy == -1 || dy == 0 {
        return Some(brick);
    }
    // 地面井口上方留 2 格指示角柱与南侧通道。
    if dy > rim_dy {
        if dx.abs() == 2 && sz.abs() == 2 {
            return Some(brick);
        }
        if dx == 0 && sz == 2 && dy <= rim_dy + 2 {
            return Some(AIR);
        }
        if is_wall && dy == rim_dy + 1 {
            return Some(brick);
        }
        if dx.abs() <= 1 && sz.abs() <= 1 {
            return Some(AIR);
        }
        return None;
    }
    if is_wall {
        return Some(brick);
    }
    if dx == 0 && sz == 0 {
        return Some(AIR);
    }
    // 螺旋阶梯每升 1 格前进一步，入口 (0, 1..=3, -1) 保持净空避免堵门。
    if dx == 0 && sz == -1 && (1..=3).contains(&dy) {
        return Some(AIR);
    }
    let idx = dy.rem_euclid(8) as usize;
    if (dx, sz) == STAIR_RING[idx] {
        Some(brick)
    } else {
        Some(AIR)
    }
}
