use super::*;
use crate::access::{digest, Slab};
use mw_world::Coord;

#[test]
fn travertine_tiers_sealing_and_digest() {
    let mut r = mw_world::Registry::new();
    let p = crate::palette::Palette::register(&mut r).unwrap();
    let g = crate::generator::WorldGen::standard(42, p.clone());
    let (gc, w, pr) = (
        g.ctx(),
        warp_layer(),
        crate::province::LayeredProvinces::default(),
    );
    let cx = SurfaceCtx {
        gen: &gc,
        provinces: &pr,
        portals: &crate::portals::NoPortals,
        exclusions: &crate::surface_ctx::NoExclusion,
    };
    let s = (-25..=25)
        .find_map(|z| (-25..=25).find_map(|x| site_in_cell(&cx, x, z)))
        .unwrap();
    let (mut m, mut ok, (sx, sz)) = (0u8, false, s.cell_center.1);
    for z in sz - REACH_TRAV..=sz + REACH_TRAV {
        for x in sx - REACH_TRAV..=sx + REACH_TRAV {
            let Kind::Pool(t, d) = cell_kind(&s, 42, x, z, &w) else {
                continue;
            };
            assert!((1..=2).contains(&d));
            m |= 1u8 << t;
            if !ok {
                let y = s.water_y(t) - d;
                let q = mw_world::BlockPos::new(x as Coord, y as Coord, z as Coord).chunk();
                let (mut a, mut b) = (Slab::new(q, mw_world::AIR), Slab::new(q, mw_world::AIR));
                apply(&cx, &mut a);
                let _ = voronoi_edge(42, x, z);
                apply(&cx, &mut b);
                assert_eq!(
                    (a.get(x, y, z), digest(&a.chunk)),
                    (Some(p.decor.limestone), digest(&b.chunk))
                );
                let mut e = crate::envelope::column_envelope(&gc, x, z);
                apply_travertine_envelope(&cx, x, z, &mut e);
                assert_eq!(e.water_tone_override, Some(WATER_TONE_TRAVERTINE));
                ok = true;
            }
            for &(ox, oz) in &DIRS {
                let nk = cell_kind(&s, 42, x + ox, z + oz, &w);
                assert!(matches!(nk, Kind::Rim(_)) || matches!(nk, Kind::Pool(nt, _) if nt == t));
            }
        }
    }
    assert!(ok && (4..=7).contains(&s.step.0) && (0..=3).any(|k| (m >> k) & 0xF == 0xF));
}
