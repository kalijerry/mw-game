//! 耐金属指示植物簇放置规则（绑定 `version = 2` 与盐槽 `0xEB4`）。
//!
//! 复用 [`crate::vein_clues::query_chunk_clues`] 只读查询接口，仅在真实可见矿脉的
//! 中景环带内且地表上方为空气时种植低矮指示植物，绝不破坏树木、水域或现有装饰。

use crate::access::{ChunkAccess, SIZE};
use crate::decor::Flora;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2_versioned};
use crate::palette::{BlockId, Palette};
use crate::province::LayeredProvinces;
use crate::terrain::SEA_LEVEL;
use crate::vein_clues::{d2, query_chunk_clues, VeinClueSpec, SALT_CLUE_FLORA};
use crate::vein_types::VEIN_VERSION;

/// 阶段名。
pub const VEIN_FLORA_CLUE_STAGE_NAME: &str = "vein-flora-clues-v2";
/// 指示植物簇内环半径（格）。
pub const FLORA_RING_INNER: i64 = 4;
/// 指示植物簇外环半径（格）。
pub const FLORA_RING_OUTER: i64 = 24;

/// 根据主矿种挑选耐金属指示植物（仅复用已有 `Flora` 变体）。
pub fn indicator_flora_for(p: &Palette, main_ore: BlockId) -> Flora {
    if main_ore == p.ore[1] {
        // 铜：金黄低花/干草圈
        Flora::BloomGold
    } else if main_ore == p.ore[4] || main_ore == p.ore[5] {
        // 锌/镍：特异枯草环
        Flora::DryTuft
    } else if main_ore == p.ore[0] || main_ore == p.ore[6] {
        // 铁/硫：锈色红菇或旱灌木
        Flora::ShroomRed
    } else if main_ore == p.ore[3] || main_ore == p.ore[7] {
        // 锡/石英：蓝花或蕨类指示
        Flora::BloomBlue
    } else {
        Flora::Fern
    }
}

fn pick_flora(seed: i64, p: &Palette, spec: &VeinClueSpec, x: i64, z: i64) -> Option<Flora> {
    let (gx, gz) = spec.gossan_xz;
    let dist = d2(x, z, gx, gz).isqrt() as i64;
    if !(FLORA_RING_INNER..=FLORA_RING_OUTER).contains(&dist) {
        return None;
    }
    let h = hash2_versioned(VEIN_VERSION, seed, SALT_CLUE_FLORA, x, z);
    let pct = if dist <= 12 { 16 } else { 8 };
    if below(h, 100) >= pct {
        return None;
    }
    if below(h.rotate_left(16), 3) == 0 {
        Some(Flora::DryTuft)
    } else {
        Some(indicator_flora_for(p, spec.main_ore))
    }
}

/// 指示植物簇生成阶段（挂载于 `vein-clues-v2` 之后）。
#[derive(Clone, Debug, Default)]
pub struct VeinFloraClueStage {
    provinces: LayeredProvinces,
}

impl VeinFloraClueStage {
    /// 创建默认的指示植物簇阶段。
    pub fn new() -> Self {
        Self::default()
    }
}

impl Stage for VeinFloraClueStage {
    fn name(&self) -> &'static str {
        VEIN_FLORA_CLUE_STAGE_NAME
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let clues = query_chunk_clues(ctx, &self.provinces, ox, oz);
        if clues.is_empty() {
            return;
        }
        let p = ctx.palette;
        let oy_hi = oy + SIZE - 1;
        for lz in 0..SIZE {
            let z = oz + lz;
            for lx in 0..SIZE {
                let x = ox + lx;
                let sy = ctx.height.surface(ctx.seed, x, z);
                let py = sy.saturating_add(1);
                if sy <= SEA_LEVEL || py < oy || py > oy_hi {
                    continue;
                }
                // 仅在空气上放置，不破坏树木与既有植物/装饰。
                if chunk.get(x, py, z) != Some(p.air) {
                    continue;
                }
                let Some(ground) = chunk.get(x, sy, z) else {
                    continue;
                };
                if ground == p.air || ground == p.water || p.is_tree(ground) {
                    continue;
                }
                let mut chosen = None;
                for (_, spec) in &clues {
                    if let Some(f) = pick_flora(ctx.seed, p, spec, x, z) {
                        chosen = Some(f);
                        break;
                    }
                }
                if let Some(flora) = chosen {
                    chunk.set(x, py, z, p.decor.flora(flora));
                }
            }
        }
    }
}

/// 扫描出生点周围矿脉征兆与起步露头：`(96格露头, 燃料或铁铜提示, 首小时原型数)`。
pub(crate) fn scan_starter_veins(
    wg: &crate::WorldGen,
    sp: (i64, i64),
    r: i64,
    hr: i64,
) -> (bool, bool, usize) {
    use crate::vein_clues::clue_spec;
    use crate::vein_layout::veins_intersecting;
    use crate::vein_types::{Vec3i, VeinAabb};
    let (prov, r2) = (LayeredProvinces::default(), i128::from(r * r));
    let b = VeinAabb::new(
        Vec3i::new(sp.0 - hr, i64::MIN / 4, sp.1 - hr),
        Vec3i::new(sp.0 + hr, i64::MAX / 4, sp.1 + hr),
    );
    let starter = [wg.palette.ore[0], wg.palette.ore[1], wg.palette.ore[2]];
    let (mut mask, mut out, mut hint) = (0u16, false, false);
    for v in veins_intersecting(wg.seed, b, &*wg.height, &*wg.climate, &prov, &wg.palette) {
        mask |= 1u16 << (v.archetype as u8);
        let c = clue_spec(wg.seed, &v, &*wg.height);
        if c.visible && d2(c.gossan_xz.0, c.gossan_xz.1, sp.0, sp.1) <= r2 {
            (out, hint) = (true, hint || starter.contains(&v.main_ore));
        }
    }
    let k = wg.deposits.kinds();
    for d in wg.deposits.anchors_in(
        wg.seed,
        &*wg.height,
        sp.0 - r - 4,
        sp.1 - r - 4,
        sp.0 + r + 4,
        sp.1 + r + 4,
    ) {
        if d.columns(wg.seed, &*wg.height, k)
            .iter()
            .any(|c| d2(c.0, c.1, sp.0, sp.1) <= r2)
        {
            (out, hint) = (true, hint || starter.contains(&k[d.kind].main.0));
        }
    }
    (out, hint, mask.count_ones() as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::Palette;
    use mw_world::Registry;

    #[test]
    fn indicator_flora_differentiates_major_ore_families() {
        let mut reg = Registry::new();
        let p = Palette::register(&mut reg).unwrap();
        assert_eq!(indicator_flora_for(&p, p.ore[1]), Flora::BloomGold);
        assert_eq!(indicator_flora_for(&p, p.ore[4]), Flora::DryTuft);
        assert_eq!(indicator_flora_for(&p, p.ore[0]), Flora::ShroomRed);
        assert_eq!(indicator_flora_for(&p, p.ore[3]), Flora::BloomBlue);
    }
}
