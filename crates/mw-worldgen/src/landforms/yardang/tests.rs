use super::*;
use crate::access::{digest, Slab};
use crate::generator::WorldGen;
use crate::palette::Palette;
use crate::portals::NoPortals;
use crate::province::LayeredProvinces;
use crate::surface_ctx::NoExclusion;
use mw_world::Coord;
use mw_world::{ChunkPos, Registry, AIR};

#[test]
fn yardang_aspect_ratio_hoodoo_cap_and_determinism() {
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
    assert!(ridge_height(&ctx, 0, 0).is_none());
    let hd = (-40..=40)
        .flat_map(|z| (-40..=40).map(move |x| (x, z)))
        .find_map(|(x, z)| hoodoo_in_cell(&ctx, x, z))
        .expect("应找到顶盖石林");
    assert!((10..=22).contains(&hd.height) && hd.r_cap > hd.r_neck);
    let dir_span = |x: i64, z: i64, dx: i64, dz: i64, s: i64| {
        (1..=120)
            .take_while(|&k| {
                ridge_height(&ctx, x + s * dx * k / 256, z + s * dz * k / 256)
                    .is_some_and(|(h, _)| h > 0)
            })
            .count() as i64
    };
    let mut ratio = 0_i64;
    for z in (-1500..=1500).step_by(8) {
        for x in (-1500..=1500).step_by(8) {
            if ridge_height(&ctx, x, z).is_some_and(|(h, _)| h >= 8) {
                let (c, s) = wind_dir(42, x, z);
                let al = 1 + dir_span(x, z, c, s, 1) + dir_span(x, z, c, s, -1);
                let cr = (1 + dir_span(x, z, -s, c, 1) + dir_span(x, z, -s, c, -1)).max(1);
                ratio = ratio.max(al * 10 / cr);
            }
        }
    }
    assert!(ratio >= 25, "ratio={ratio}");
    let p = ChunkPos::new(
        (hd.cx >> 4) as Coord,
        ((hd.base + hd.height - 2) >> 4) as Coord,
        (hd.cz >> 4) as Coord,
    );
    let (mut a, mut b) = (Slab::new(p, AIR), Slab::new(p, AIR));
    apply(&ctx, &mut a);
    let _ = hoodoo_in_cell(&ctx, hd.cell.0 + 1, hd.cell.1);
    apply(&ctx, &mut b);
    assert_eq!(digest(&a.chunk), digest(&b.chunk));
    let (ox, oy, oz) = a.origin();
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            for y in oy..oy + SIZE {
                if hd.solid_at(x, y, z) && !hd.solid_at(x, y - 1, z) {
                    assert!(!is_falling(&pal, a.get(x, y, z).unwrap_or(AIR)));
                }
            }
        }
    }
}
