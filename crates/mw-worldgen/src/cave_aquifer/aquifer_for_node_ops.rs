//! 从 `cave_aquifer` 拆出：`aquifer_for_node`、`seal`、`apply_spec` 等。

use super::*;

/// 若节点为高湿域 `A7Aquifer`，构造其确定性虹吸暗河实例。
pub fn aquifer_for_node(seed: i64, node: &CaveNode) -> Option<AquiferSpec> {
    if node.kind != CaveKind::A7Aquifer || ZoneParams::sample(seed, node.x, node.z).hydro < 45 {
        return None;
    }
    let id = (node.id.rx, node.id.local as i64, node.id.rz);
    let h = |s| hash3_versioned(VER, seed, s, id.0, id.1, id.2);
    let (hg, hh, hc, hb) = (
        h(SALT_A7_GATE),
        h(SALT_A7_HEAD),
        h(SALT_A7_CEIL),
        h(SALT_A7_BELL_R),
    );
    let (ux, uz) = DIRS16[below(hg, 16) as usize];
    let slen = (6 + below(hc, 9) as i64).min(14);
    let (b0, b1) = (
        7 + below(hb, 6) as i64,
        7 + below(hb.rotate_left(16), 6) as i64,
    );
    let len = 64 + below(hg.rotate_left(12), 65) as i64;
    let h_head = 16 + below(hh, 11) as i64;
    let bc = [-(slen / 2 + b0 - 2), slen / 2 + b1 - 2];
    let lc = SiphonLoop {
        x0: node.x,
        z0: node.z,
        ux,
        uz,
        len,
        h_head,
        bell_centers: bc,
        siphon_len: slen,
    };
    Some(AquiferSpec {
        loop_cfg: lc,
        radius: 3 + below(hh.rotate_left(16), 3) as i64,
        bell_r: [b0, b1],
        open_y_off: below(hc.rotate_left(16), 2) as i64,
        id,
    })
}

#[rustfmt::skip]
pub(super) fn seal(chunk: &mut dyn ChunkAccess, mask: &mut CaveMask, w: (i64, i64, i64), l: (usize, usize, usize), b: mw_world::BlockId) {
    chunk.set(w.0, w.1, w.2, b);
    mask.set_kind(l.0, l.1, l.2, CaveKind::Solid);
    mask.add_flags(l.0, l.1, l.2, CaveMask::FLAG_LINED);
}

#[rustfmt::skip]
pub(super) fn apply_spec(ctx: &GenCtx, sp: &AquiferSpec, mask: &mut CaveMask, chunk: &mut dyn ChunkAccess) {
    let ((ox, oy, oz), p, mb) = (chunk.origin(), ctx.palette, sp.bell_r[0].max(sp.bell_r[1]));
    let (y0, y1) = (oy.max(sp.loop_cfg.h_head - mb - 3).max(1), (oy + SIZE - 1).min(sp.loop_cfg.h_head + mb + 3));
    let w_adj = |x: i64, y: i64, z: i64| N6.iter().any(|&(dx, dy, dz)| sp.fill_at(ctx, (x + dx, y + dy, z + dz)) == Some(Fill::Water));
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let ((lx, lz), surf) = (((x - ox) as usize, (z - oz) as usize), ctx.height.surface(ctx.seed, x, z));
            let deep_y = ZoneParams::sample(ctx.seed, x, z).deep_y as i64;
            for y in y0..=y1 {
                let ly = (y - oy) as usize;
                if mask.is_protected(lx, ly, lz) || mask.kind(lx, ly, lz).priority() > CaveKind::A7Aquifer.priority() { continue; }
                let (w, l) = ((x, y, z), (lx, ly, lz));
                match sp.fill_at(ctx, w) {
                    Some(Fill::Water) => { chunk.set(x, y, z, p.water); mask.set_kind_if_higher(lx, ly, lz, CaveKind::A7Aquifer); mask.add_flags(lx, ly, lz, CaveMask::FLAG_FLOODED); }
                    Some(Fill::Air) => {
                        mask.set_kind_if_higher(lx, ly, lz, CaveKind::A7Aquifer);
                        if mask.kind(lx, ly, lz) == CaveKind::A7Aquifer && chunk.get(x, y, z).is_some_and(|b| b == p.air || p.is_rock(b)) { chunk.set(x, y, z, p.air); }
                    }
                    Some(Fill::Gravel) => { chunk.set(x, y, z, p.gravel); mask.set_kind(lx, ly, lz, CaveKind::Solid); }
                    Some(Fill::Bank) => seal(chunk, mask, w, l, if y < deep_y { p.decor.deep_stone } else { p.stone }),
                    None if can_carve_at(ctx, &NoPortals, x, y, z, surf) && (w_adj(x, y, z) || sp.in_extended(ctx.seed, w)) => seal(chunk, mask, w, l, if y < deep_y { p.decor.deep_stone } else { p.stone }),
                    _ => {}
                }
            }
        }
    }
}

impl CavePass for AquiferPass {
    fn name(&self) -> &'static str {
        "cave-aquifer-5b"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        _: ZoneParams,
        _: &CaveBlocksV2,
        mask: &mut CaveMask,
        chunk: &mut dyn ChunkAccess,
    ) {
        let (ox, oy, oz) = chunk.origin();
        let (lo, hi) = ((ox, oy, oz), (ox + SIZE - 1, oy + SIZE - 1, oz + SIZE - 1));
        let (cx, cz) = ((ox + 8).div_euclid(REGION), (oz + 8).div_euclid(REGION));
        for rz in cz - 1..=cz + 1 {
            for rx in cx - 1..=cx + 1 {
                for node in region_nodes(ctx.seed, rx, rz) {
                    if let Some(sp) =
                        aquifer_for_node(ctx.seed, &node).filter(|s| s.in_aabb(lo, hi))
                    {
                        apply_spec(ctx, &sp, mask, chunk);
                    }
                }
            }
        }
    }
}

impl AquiferPass {
    /// 创建默认的 `5b` 子阶段。
    pub const fn new() -> Self {
        Self
    }
}
