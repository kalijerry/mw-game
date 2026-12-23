//! 铺满：草丛之间的空地补上一层矮草。只有要求铺满的画法才用（写实版材质包）。

use super::clump::{hash, unit};
use super::{has_room, look, stand, Blade, COVER_WIDE, INSET};
use crate::coords::BlockPos;
use crate::face::Sampler;
use crate::finish::Cover;
use crate::mesh::MeshData;

/// 矮草最矮多高、高度能差多少（方块）。
const LOW: f32 = 0.3;
const SPREAD: f32 = 0.24;
/// 从哪一档起铺。稀疏档照旧只有草丛。
const RANK: u8 = 2;
/// 贴图底部矮草簇占整张高度的多少；整簇压进面片，草尖和草根都在。
const SHEET: f32 = 9. / 32.;

/// 给没长草丛的一格补两片交叉的矮草；上面被占着或档位太低时返回 `false`。
pub(super) fn fill(
    s: &Sampler,
    pos: BlockPos,
    local: [i32; 3],
    cover: Cover,
    level: u8,
    mesh: &mut MeshData,
) -> bool {
    let above = pos.offset([0, 1, 0]);
    if level < RANK || !has_room(s, s.block(above)) {
        return false;
    }
    let look = look(s, above, cover.texture);
    let h = hash(pos.z, pos.y, pos.x ^ 0x2F);
    let tall = LOW + SPREAD * unit(h, 0);
    let shift = |bits| (unit(h, bits) - 0.5) * 0.3;
    let foot = [
        local[0] as f32 + 0.5 + shift(8),
        local[1] as f32 + 1.,
        local[2] as f32 + 0.5 + shift(16),
    ];
    for k in 0..2u8 {
        let left = f32::from((h >> (28 + k)) as u8 & 1) * 0.5;
        let blade = Blade {
            foot,
            yaw: unit(h, 24) * std::f32::consts::PI + f32::from(k) * std::f32::consts::FRAC_PI_2,
            wide: COVER_WIDE,
            tall,
            lean: [shift(4) * tall, shift(12) * tall],
            rank: RANK,
            u: [left + INSET, left + 0.5 - INSET],
            v: [1. - SHEET, 1.],
        };
        stand(&blade, &look, mesh);
    }
    true
}
