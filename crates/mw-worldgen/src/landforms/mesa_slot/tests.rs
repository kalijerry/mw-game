use super::*;
use crate::access::{digest, Slab};
use crate::envelope::column_envelope;
use crate::generator::WorldGen;
use crate::portals::NoPortals;
use crate::province::LayeredProvinces;
use crate::surface_ctx::NoExclusion;
use mw_world::Coord;
use mw_world::{ChunkPos, Registry, AIR};

fn pos_at(x: i64, y: i64, z: i64) -> ChunkPos {
    ChunkPos::new(
        x.div_euclid(16) as Coord,
        y.div_euclid(16) as Coord,
        z.div_euclid(16) as Coord,
    )
}

#[test]
fn mesa_flat_top_slot_overhang_and_determinism() {
    let pal = Palette::register(&mut Registry::new()).unwrap();
    let (gen, provs) = (
        WorldGen::standard(42, pal.clone()),
        LayeredProvinces::default(),
    );
    let gctx = gen.ctx();
    let ctx = SurfaceCtx {
        gen: &gctx,
        provinces: &provs,
        portals: &NoPortals,
        exclusions: &NoExclusion,
    };
    assert!(mesa_column_at(&ctx, 0, 0).is_none());
    let (mut best, mut ov, mut slot) = (0_i64, false, None);
    for z in (-1500..=1500).step_by(4) {
        let (mut run, mut last) = (0_i64, None);
        for x in -1500..=1500 {
            let Some(c) = mesa_column_at(&ctx, x, z) else {
                (run, last) = (0, None);
                continue;
            };
            run = if last.is_some_and(|h: i64| (h - c.top_h).abs() <= 1) {
                run + 1
            } else {
                1
            };
            last = Some(c.top_h);
            best = best.max(run);
            if let Some(f) = c.slot_floor.filter(|_| c.slot_dist <= c.w_bot + 1) {
                slot = slot.or(Some((x, z, c)));
                let d = c.top_h - f;
                let w = |dy| {
                    slot_half_width(
                        c.w_bot,
                        dy,
                        d,
                        undercut_amount(L_UNDERCUT.sample3(42, x, f + dy, z)),
                    )
                };
                ov |= (d - 4..d).map(w).min() < (1..=4).map(w).max();
            }
        }
    }
    assert!(best >= 40 && ov, "flat={best} ov={ov}");
    let (sx, sz, sc) = slot.expect("应存在一线天");
    let mut env = column_envelope(&gctx, sx, sz);
    apply_envelope(&ctx, sx, sz, &mut env);
    assert_eq!(env.carve_hint, sc.slot_floor);
    let p = pos_at(sx, sc.top_h - 4, sz);
    let (mut a, mut b) = (Slab::new(p, AIR), Slab::new(p, AIR));
    apply(&ctx, &mut a);
    let _ = mesa_column_at(&ctx, sx + 97, sz - 43);
    apply(&ctx, &mut b);
    assert_eq!(digest(&a.chunk), digest(&b.chunk));
    let (ox, oy, oz) = a.origin();
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            for y in oy + 1..oy + SIZE {
                let cur = a.get(x, y, z).unwrap_or(AIR);
                assert!(a.get(x, y - 1, z) != Some(AIR) || !is_falling(&pal, cur));
                assert!(cur != pal.red_sand || a.get(x, y - 1, z) == Some(pal.decor.sandstone));
            }
        }
    }
}
