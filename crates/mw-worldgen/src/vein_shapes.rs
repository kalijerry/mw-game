//! 五类核心三维矿脉骨架原型构造器（+ 两类 S05 预留描述符）。
//!
//! 全部几何参数由显式 `version = 2` 整数散列（`0xE70..=0xE7F`）派生，零浮点。
//! 断层分叉矿筋强制满足：起点位于主脉轴，终点要么回连主脉轴要么平滑尖灭至 `r_b = 0`。

pub use crate::vein_stage::eval_vein;

use crate::hash::{below, hash2_versioned, hash3_versioned};
use crate::palette::BlockId;
use crate::vein_capsule::{union_aabb_scaled, Q10};
use crate::vein_types::{
    Vec3i, VeinArchetype, VeinCapsule, VeinDescriptor, SALT_VEIN_AXIS, SALT_VEIN_BRANCH,
    SALT_VEIN_PINCH, SALT_VEIN_ROOT, SALT_VEIN_SIZE, SALT_VEIN_STRATA_FAULT, VEIN_VERSION,
};

const FLOOR: i64 = 4;

fn seg(a: Vec3i, b: Vec3i, ra: i64, rb: i64, is_stringer: bool) -> VeinCapsule {
    VeinCapsule {
        a,
        b,
        r_a_q10: ra,
        r_b_q10: rb,
        is_stringer,
        pinch_amp_q10: 0,
        pinch_cycles: 0,
        pinch_phase: 0,
    }
}

fn h3(seed: i64, salt: u32, p: Vec3i) -> u64 {
    hash3_versioned(VEIN_VERSION, seed, salt, p.x, p.y, p.z)
}

#[rustfmt::skip]
fn dir_pair(h: u64) -> (i64, i64) {
    const DIRS: [(i64, i64); 16] = [
        (1000, 0), (924, 383), (707, 707), (383, 924),
        (0, 1000), (-383, 924), (-707, 707), (-924, 383),
        (-1000, 0), (-924, -383), (-707, -707), (-383, -924),
        (0, -1000), (383, -924), (707, -707), (924, -383),
    ];
    DIRS[below(h, DIRS.len() as u64) as usize]
}

fn lerp3(a: Vec3i, b: Vec3i, t_q10: i64) -> Vec3i {
    let (t, inv) = (t_q10 as i128, (1024 - t_q10) as i128);
    let mix = |u: i64, v: i64| {
        let num = u as i128 * inv + v as i128 * t;
        ((num + if num >= 0 { 512 } else { -512 }) / 1024) as i64
    };
    Vec3i::new(mix(a.x, b.x), mix(a.y, b.y), mix(a.z, b.z))
}

fn desc(
    meta: (u64, VeinArchetype, Vec3i),
    main_ore: BlockId,
    root: Option<(Vec3i, BlockId)>,
    capsules: Vec<VeinCapsule>,
    scale_q10: [i64; 3],
    fault: (i64, i64),
) -> VeinDescriptor {
    let (id, archetype, anchor) = meta;
    let pad = if archetype == VeinArchetype::Stratiform {
        fault.0.abs() + 2
    } else {
        2
    };
    let aabb = union_aabb_scaled(&capsules, scale_q10, pad);
    VeinDescriptor {
        id,
        archetype,
        anchor,
        main_ore,
        root,
        aabb,
        capsules,
        scale_q10,
        fault_shift_y: fault.0,
        fault_plane_x: fault.1,
    }
}

/// 构造指定原型矿脉的完整骨架描述符。
pub fn build_vein(
    seed: i64,
    id: u64,
    arch: VeinArchetype,
    p: Vec3i,
    ore: BlockId,
    root_id: BlockId,
) -> VeinDescriptor {
    match arch {
        VeinArchetype::Stratiform => stratiform(seed, id, p, ore, root_id),
        VeinArchetype::FaultLode => fault_lode(seed, id, p, ore, root_id),
        VeinArchetype::PorphyryDome => porphyry(seed, id, p, ore, root_id),
        VeinArchetype::AlluvialPlacer => placer(seed, id, p, ore),
        VeinArchetype::MagmaticPipe => pipe(seed, id, p, ore, root_id),
        _ => {
            let cap = vec![seg(p, Vec3i::new(p.x, p.y + 4, p.z), 2 * Q10, Q10, false)];
            desc(
                (id, arch, p),
                ore,
                Some((p, root_id)),
                cap,
                [Q10; 3],
                (0, 0),
            )
        }
    }
}

fn stratiform(seed: i64, id: u64, p: Vec3i, ore: BlockId, root_id: BlockId) -> VeinDescriptor {
    let (ha, hs) = (h3(seed, SALT_VEIN_AXIS, p), h3(seed, SALT_VEIN_SIZE, p));
    let hf = h3(seed, SALT_VEIN_STRATA_FAULT, p);
    let (dx, dz) = dir_pair(ha);
    let hl = 24 + below(hs, 33) as i64;
    let sy = below(ha.rotate_left(16), 9) as i64 - 4;
    let ry = (1 + below(hs.rotate_left(16), 2) as i64) * Q10;
    let a = Vec3i::new(
        p.x - dx * hl / 1000,
        (p.y - sy).max(FLOOR + 2),
        p.z - dz * hl / 1000,
    );
    let b = Vec3i::new(
        p.x + dx * hl / 1000,
        (p.y + sy).max(FLOOR + 2),
        p.z + dz * hl / 1000,
    );
    let shift = if below(hf, 100) < 45 {
        below(hf.rotate_left(12), 7) as i64 - 3
    } else {
        0
    };
    let fx = p.x + below(hf.rotate_left(24), 21) as i64 - 10;
    let mut main = seg(a, b, ry * 3, ry * 3, false);
    main.pinch_amp_q10 = Q10 / 2;
    main.pinch_cycles = 2;
    main.pinch_phase = below(hs.rotate_left(32), Q10 as u64) as i64;
    let sc = [Q10 / 2, Q10 * 3, Q10 / 2];
    desc(
        (id, VeinArchetype::Stratiform, p),
        ore,
        Some((p, root_id)),
        vec![main],
        sc,
        (shift, fx),
    )
}

fn fault_lode(seed: i64, id: u64, p: Vec3i, ore: BlockId, root_id: BlockId) -> VeinDescriptor {
    let (ha, hs) = (h3(seed, SALT_VEIN_AXIS, p), h3(seed, SALT_VEIN_SIZE, p));
    let (hb, hp) = (h3(seed, SALT_VEIN_BRANCH, p), h3(seed, SALT_VEIN_PINCH, p));
    let (dx, dz) = dir_pair(ha);
    let (hl, dy) = (
        22 + below(hs, 15) as i64,
        12 + below(hs.rotate_left(16), 12) as i64,
    );
    let r = Q10 * 3 / 2 + below(hs.rotate_left(24), Q10 as u64) as i64;
    let a = Vec3i::new(
        p.x - dx * hl / 1000,
        (p.y - dy).max(FLOOR + 2),
        p.z - dz * hl / 1000,
    );
    let b = Vec3i::new(p.x + dx * hl / 1000, p.y + dy, p.z + dz * hl / 1000);
    let mut main = seg(a, b, r, r, false);
    // r >= 1.5 格且束缩 <= 1/3 格 => 最小有效半径 >= 1.167 格 > 四舍五入误差 sqrt(3)/2 = 0.866 格，
    // 数学上保证全部挂点与回连点恒落于主脉体内。
    main.pinch_amp_q10 = Q10 / 3;
    main.pinch_cycles = 3;
    main.pinch_phase = below(hp, Q10 as u64) as i64;
    let mut caps = vec![main];
    // 奇数分叉回连主脉，偶数分叉尖灭至 r_b = 0，确保零无尾断头。
    let (px, pz) = (-dz, dx);
    for i in 0..(1 + below(hb, 3) as usize) {
        let sign = if i % 2 == 0 { 1 } else { -1 };
        let t0 = 250 + (i as i64) * 180;
        let s0 = lerp3(a, b, t0);
        let lat = (6 + below(hb.rotate_left(8 + i as u32 * 7), 8) as i64) * sign;
        let off = |step: i64, dy: i64| {
            Vec3i::new(
                s0.x + px * lat / 1000 + dx * step / 1000,
                (s0.y + dy).max(FLOOR + 2),
                s0.z + pz * lat / 1000 + dz * step / 1000,
            )
        };
        if i % 2 == 1 {
            let mid = off(6, 4);
            let join = lerp3(a, b, (t0 + 260).min(880));
            caps.push(seg(s0, mid, Q10, Q10 * 3 / 4, true));
            caps.push(seg(mid, join, Q10 * 3 / 4, Q10, true));
        } else {
            caps.push(seg(s0, off(12, 6), Q10, 0, true));
        }
    }
    let rt = 300
        + below(
            hash2_versioned(VEIN_VERSION, seed, SALT_VEIN_ROOT, p.x, p.z),
            400,
        ) as i64;
    let root = Some((lerp3(a, b, rt), root_id));
    desc(
        (id, VeinArchetype::FaultLode, p),
        ore,
        root,
        caps,
        [Q10; 3],
        (0, 0),
    )
}

fn porphyry(seed: i64, id: u64, p: Vec3i, ore: BlockId, root_id: BlockId) -> VeinDescriptor {
    let hs = h3(seed, SALT_VEIN_SIZE, p);
    let r_top = (20 + below(hs, 22) as i64) * Q10;
    let r_bot = (6 + below(hs.rotate_left(16), 8) as i64) * Q10;
    let depth = (50 + below(hs.rotate_left(24), 40) as i64).min(p.y - FLOOR + 36);
    let top = Vec3i::new(p.x, p.y + 10, p.z);
    let bot = Vec3i::new(p.x, (top.y - depth.max(40)).max(FLOOR + 2), p.z);
    let root = Some((Vec3i::new(p.x, (top.y + bot.y) / 2, p.z), root_id));
    desc(
        (id, VeinArchetype::PorphyryDome, p),
        ore,
        root,
        vec![seg(top, bot, r_top, r_bot, false)],
        [Q10; 3],
        (0, 0),
    )
}

fn placer(seed: i64, id: u64, p: Vec3i, ore: BlockId) -> VeinDescriptor {
    let (ha, hs) = (h3(seed, SALT_VEIN_AXIS, p), h3(seed, SALT_VEIN_SIZE, p));
    let (dx, dz) = dir_pair(ha);
    let (px, pz) = (-dz, dx);
    let (segs, step) = (6_usize, 8 + below(hs, 5) as i64);
    let mut caps = Vec::with_capacity(segs);
    let mut prev = Vec3i::new(
        p.x - dx * (step * 3) / 1000,
        p.y,
        p.z - dz * (step * 3) / 1000,
    );
    for i in 1..=segs {
        let sway = if i % 2 == 0 { 5 } else { -5 };
        let next = Vec3i::new(
            prev.x + dx * step / 1000 + px * sway / 1000,
            p.y,
            prev.z + dz * step / 1000 + pz * sway / 1000,
        );
        let r = (2 + below(hs.rotate_left(i as u32 * 5), 4) as i64) * Q10;
        caps.push(seg(prev, next, r, r, false));
        prev = next;
    }
    desc(
        (id, VeinArchetype::AlluvialPlacer, p),
        ore,
        None,
        caps,
        [Q10, Q10 * 3, Q10],
        (0, 0),
    )
}

fn pipe(seed: i64, id: u64, p: Vec3i, ore: BlockId, root_id: BlockId) -> VeinDescriptor {
    let hs = h3(seed, SALT_VEIN_SIZE, p);
    let r = (4 + below(hs, 6) as i64) * Q10;
    let span = 60 + below(hs.rotate_left(16), 81) as i64;
    let bot_y = FLOOR + 2;
    let top_y = (bot_y + span).min(p.y + span / 2).max(bot_y + 48);
    let mut main = seg(
        Vec3i::new(p.x, bot_y, p.z),
        Vec3i::new(p.x + 2, top_y, p.z - 2),
        r,
        r * 4 / 5,
        false,
    );
    main.pinch_amp_q10 = Q10 / 2;
    main.pinch_cycles = 2;
    let root = Some((Vec3i::new(p.x, bot_y + 6, p.z), root_id));
    desc(
        (id, VeinArchetype::MagmaticPipe, p),
        ore,
        root,
        vec![main],
        [Q10; 3],
        (0, 0),
    )
}
