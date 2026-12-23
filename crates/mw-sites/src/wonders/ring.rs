//! 奇观 3：`wonder_resonance_ring`（古日冕共鸣石环）。
//!
//! 直径 `31` 的 12 柱巨石圆环环绕下沉石盘（内嵌铜/铁四方刻度），
//! 外围 6 座对称星位基座以纯底座材质呼应 6 大谱系意象，
//! 中央经隐蔽活板门通往圆形星图密室（`ruin_sealed_chest` 仅就地撬开）。

use super::{WonderOutput, WonderParams};
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_worldgen::terrain::HeightSource;

/// 12 等分圆周单位偏移（放大 1000 倍，纯整数零浮点）。
const RING_12: [(i64, i64); 12] = [
    (1000, 0),
    (866, 500),
    (500, 866),
    (0, 1000),
    (-500, 866),
    (-866, 500),
    (-1000, 0),
    (-866, -500),
    (-500, -866),
    (0, -1000),
    (500, -866),
    (866, -500),
];

/// 6 座对称星位基座角度（每 60° 一座，纯整数零浮点）。
const STAR_6: [(i64, i64); 6] = [
    (1000, 0),
    (500, 866),
    (-500, 866),
    (-1000, 0),
    (-500, -866),
    (500, -866),
];

pub(super) fn build(
    site: &PlannedSite,
    params: WonderParams,
    _height: &dyn HeightSource,
    palette: &BlockPalette,
    out: &mut WonderOutput,
) {
    let m = &palette.wonders;
    let [ax, ay, az] = site.anchor;

    // 1. 下沉圆形石盘（r = 11，内嵌铜块/铁块四方刻度）
    for dz in -11..=11i64 {
        for dx in -11..=11i64 {
            let d2 = dx * dx + dz * dz;
            if d2 > 121 {
                continue;
            }
            let blk = if dx == 0 && dz == 0 {
                m.iron_block
            } else if (dx == 0 || dz == 0) && (9..=81).contains(&d2) {
                if (dx + dz).abs() % 2 == 0 {
                    m.copper_block
                } else {
                    m.iron_block
                }
            } else if d2 >= 100 {
                m.limestone
            } else {
                m.ruin_floor
            };
            out.set(Pass::Foundation, [ax + dx, ay - 1, az + dz], blk, true);
            out.set(Pass::Excavate, [ax + dx, ay, az + dz], m.air, false);
            out.set(Pass::Excavate, [ax + dx, ay + 1, az + dz], m.air, false);
            out.set(Pass::Excavate, [ax + dx, ay + 2, az + dz], m.air, false);
        }
    }

    // 2. 12 根巨石柱（r = 13，高 7..=14）
    for (i, &(cx, cz)) in RING_12.iter().enumerate() {
        let px = ax + (cx * 13 + if cx >= 0 { 500 } else { -500 }) / 1000;
        let pz = az + (cz * 13 + if cz >= 0 { 500 } else { -500 }) / 1000;
        let h = 7 + ((i as i64 + i64::from(params.ring_phase)) % 4) * 2 + (i % 2) as i64;
        let h = h.clamp(7, 14);
        let mat = match i % 3 {
            0 => m.limestone,
            1 => m.stone,
            _ => m.ruin_pillar,
        };
        for dy in -1..=h {
            let blk = if dy == h { m.ruin_brick } else { mat };
            out.set(Pass::Shell, [px, ay + dy, pz], blk, false);
        }
        if i % 2 == 0 {
            out.set(Pass::Fixtures, [px, ay + h + 1, pz], m.lantern, true);
        }
    }

    // 3. 外围 6 座对称星位基座（纯底座自然装饰呼应 6 大谱系意象，无附魔逻辑）
    let caps = [
        m.ruin_floor,     // Archive
        m.ice,            // Crystal
        m.lantern,        // Hearth
        m.glow_fern,      // Sylvan
        m.copper_block,   // Signal
        m.volcanic_glass, // Abyssal
    ];
    for (i, &(cx, cz)) in STAR_6.iter().enumerate() {
        let px = ax + (cx * 16 + if cx >= 0 { 500 } else { -500 }) / 1000;
        let pz = az + (cz * 16 + if cz >= 0 { 500 } else { -500 }) / 1000;
        let px = px.clamp(ax - 17, ax + 17);
        let pz = pz.clamp(az - 17, az + 17);
        out.set(Pass::Foundation, [px, ay - 1, pz], m.deep_stone, true);
        out.set(Pass::Shell, [px, ay, pz], m.limestone, true);
        out.set(Pass::Shell, [px, ay + 1, pz], m.ruin_pillar, true);
        out.set(Pass::Fixtures, [px, ay + 2, pz], caps[i], true);
    }

    // 4. 圆形地下星图密室（r = 6，ay - 10 ..= ay - 4）
    let vault_floor = ay - 10;
    let vault_ceil = ay - 4;
    for dz in -6..=6i64 {
        for dx in -6..=6i64 {
            let d2 = dx * dx + dz * dz;
            if d2 > 36 {
                continue;
            }
            let (wx, wz) = (ax + dx, az + dz);
            let f_blk = if (dx == 0 || dz == 0) && d2 <= 25 {
                m.copper_block
            } else {
                m.ruin_floor
            };
            out.set(Pass::Foundation, [wx, vault_floor, wz], f_blk, true);
            out.set(Pass::Shell, [wx, vault_ceil, wz], m.deep_stone, false);
            for y in vault_floor + 1..vault_ceil {
                if d2 >= 26 {
                    out.set(Pass::Shell, [wx, y, wz], m.ruin_brick, false);
                } else {
                    out.set(Pass::Excavate, [wx, y, wz], m.air, false);
                }
            }
        }
    }

    // 5. 隐蔽活板门竖井（hatch_wood + 不断裂 ladder_wood）
    let hatch_pos = [ax, ay - 1, az];
    out.set(Pass::Fixtures, hatch_pos, m.hatch, true);
    out.set(Pass::Excavate, [ax, ay, az], m.air, true);
    for y in vault_floor + 1..=ay - 2 {
        out.set(Pass::Excavate, [ax, y, az], m.air, true);
        out.set(Pass::Fixtures, [ax, y, az - 1], m.ladder, true);
    }

    // 6. 密室封存宝箱（UNBREAKABLE 契约件，确保四周与顶面净空可就地撬开）
    let chest_pos = [ax, vault_floor + 1, az + 3];
    out.set(Pass::Fixtures, chest_pos, m.sealed_chest, true);
    out.ensure_chest_clear(chest_pos, m.air);
    out.set(
        Pass::Fixtures,
        [ax - 2, vault_floor + 1, az + 2],
        m.lantern,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax + 2, vault_floor + 1, az + 2],
        m.spore_bulb,
        true,
    );
    out.set(
        Pass::Fixtures,
        [ax, vault_floor + 1, az - 3],
        m.iron_block,
        true,
    );
}
