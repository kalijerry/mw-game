//! 两格高的植物：丛心两片，长在合适地面上的草外圈再围几片矮的。

use super::clump::{hash, unit};
use super::{look, stand, Blade, Look, ALWAYS};
use crate::block::AIR;
use crate::coords::BlockPos;
use crate::face::Sampler;
use crate::finish::Tall;
use crate::mesh::MeshData;

/// 两格高植物的面片宽度（方块），最矮的占最高的多少。
const TALL_WIDE: f32 = 1.5;
const TALL_LOW: f32 = 0.7;
/// 高草外圈的片：离丛心多远、草尖再往外倒多少（方块，按两格高算），最高占丛心的多少。
const RING: f32 = 0.16;
const RING_SPLAY: f32 = 0.85;
const RING_TALL: [f32; 2] = [0.5, 0.82];
/// 高草外圈有几片。
const RING_BLADES: u32 = 3;

/// 两格高的植物：`pos` 上方一格空着时画整株并返回 `true`，否则不画，由调用方照一格高画。
pub(crate) fn mesh_tall(
    s: &Sampler,
    pos: BlockPos,
    local: [i32; 3],
    plant: Tall,
    mesh: &mut MeshData,
) -> bool {
    if s.block(pos.offset([0, 1, 0])) != AIR {
        return false;
    }
    let ground = || s.registry.def(s.block(pos.offset([0, -1, 0])));
    let suited = plant
        .suits_ground
        .then(|| ground()?.finish.cover?.high)
        .flatten();
    let h = hash(pos.x, pos.y, pos.z);
    let look = look(s, pos, suited.unwrap_or(plant.texture));
    let most = f32::from(plant.height.min(32)) / 16.;
    let tall = most * (TALL_LOW + (1. - TALL_LOW) * unit(h, 0));
    let shift = |bits| (unit(h, bits) - 0.5) * 0.3;
    let foot = [
        local[0] as f32 + 0.5 + shift(8),
        local[1] as f32,
        local[2] as f32 + 0.5 + shift(16),
    ];
    for k in 0..2 {
        let flip = (h >> (28 + k)) & 1 == 1;
        let blade = Blade {
            foot,
            yaw: std::f32::consts::FRAC_PI_4
                + k as f32 * std::f32::consts::FRAC_PI_2
                + (unit(h, 20) - 0.5) * 0.9,
            wide: TALL_WIDE,
            tall,
            lean: if plant.suits_ground {
                [unit(h, 4 + 9 * k) - 0.5, unit(h, 13 - 9 * k) - 0.5].map(|v| v * 0.5)
            } else {
                [0.; 2]
            },
            rank: ALWAYS,
            u: tall_sides(flip),
            // 矮的那些从根部截短，草尖总在。
            v: [0., tall / 2.],
        };
        stand(&blade, &look, mesh);
    }
    // 草丛四周再围几片矮的，朝外倒；花穗自己就是直立的，不加。
    if plant.suits_ground {
        ring(foot, tall, hash(pos.z, pos.y, pos.x ^ 0x2B), &look, mesh);
    }
    true
}

/// 两格高植物的面片取贴图正中的一段；`flip` 时左右翻过来。
fn tall_sides(flip: bool) -> [f32; 2] {
    let margin = (1. - TALL_WIDE / 2.) / 2.;
    if flip {
        [1. - margin, margin]
    } else {
        [margin, 1. - margin]
    }
}

/// 高草外圈朝外倒的矮片。
fn ring(foot: [f32; 3], tall: f32, h: u32, look: &Look, mesh: &mut MeshData) {
    let step = std::f32::consts::TAU / RING_BLADES as f32;
    for k in 0..RING_BLADES {
        let bits = hash(mw_coord::coord(h as i32), mw_coord::coord(k as i32), 91);
        let toward = unit(h, 0) * step + (k as f32 + 0.5 * unit(bits, 0)) * step;
        let out = [toward.cos(), toward.sin()];
        let low = RING_TALL[0] + (RING_TALL[1] - RING_TALL[0]) * unit(bits, 8);
        let tall = tall * low;
        let blade = Blade {
            foot: [foot[0] + out[0] * RING, foot[1], foot[2] + out[1] * RING],
            yaw: toward + std::f32::consts::FRAC_PI_2,
            wide: TALL_WIDE,
            tall,
            lean: out.map(|v| v * RING_SPLAY * tall / 2.),
            rank: ALWAYS,
            u: tall_sides(bits >> 31 == 1),
            v: [0., tall / 2.],
        };
        stand(&blade, look, mesh);
    }
}
