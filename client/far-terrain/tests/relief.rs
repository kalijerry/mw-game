//! 用地貌模块提供的石桥包络走一遍中景采样和网格，不生成真实区块。
use mw_far_terrain::{sample_bridge_columns, FarTerrain};
use mw_landmark::Relief;
use mw_scene::voxel::SpaceId;
use mw_world::{Face, Registry};
use mw_worldgen::envelope::column_envelope;
use mw_worldgen::landforms::bridge3d::{apply_bridge_envelope, bridge_in_cell, sample_axis};
use mw_worldgen::portals::NoPortals;
use mw_worldgen::province::LayeredProvinces;
use mw_worldgen::surface_ctx::{NoExclusion, SurfaceCtx};
use mw_worldgen::{Palette, WorldGen};

#[test]
fn natural_arch_retains_its_lower_surface() {
    let palette = Palette::register(&mut Registry::new()).unwrap();
    let world = WorldGen::standard_v2(42, palette);
    let ctx = SurfaceCtx {
        gen: &world.ctx(),
        provinces: &LayeredProvinces::default(),
        portals: &NoPortals,
        exclusions: &NoExclusion,
    };
    for range in [-13..=-1, 1..=13] {
        let bridge = range
            .clone()
            .flat_map(|z| range.clone().map(move |x| (x, z)))
            .find_map(|(x, z)| bridge_in_cell(&ctx, x, z))
            .unwrap();
        let ((x, _, z), _) = sample_axis(&bridge, 16);
        let min = [x - 36, z - 36];
        let max = [x + 36, z + 36];
        let flat = FarTerrain::new(42, true, 2).unwrap();
        assert!(
            sample_bridge_columns(&ctx, min, max, |x, z| flat.column_envelope(x, z)).is_empty()
        );
        let columns = sample_bridge_columns(&ctx, min, max, |x, z| {
            let mut env = column_envelope(ctx.gen, x, z);
            apply_bridge_envelope(&ctx, x, z, &mut env);
            env
        });
        let (bottom, top, _) = *columns
            .iter()
            .find(|(p, _, _)| (p.x, p.z) == (x, z))
            .unwrap();
        let ground = column_envelope(ctx.gen, x, z).base_top.0;
        assert!(bottom.y > ground + 1);
        assert!(top >= bottom.y);
        let mut relief = Relief::new(columns.into_iter().map(|(p, y, _)| (p, y, 1))).unwrap();
        let draw = relief.draw(SpaceId(21), |_| false);
        assert!(draw.meshes.iter().any(|m| {
            let o = draw.place.at + glam::DVec3::from_array(m.origin());
            m.opaque.vertices.chunks_exact(4).any(|quad| {
                let corner = o + glam::Vec3::from_array(quad[0].pos).as_dvec3();
                quad[0].normal == Face::NegY as u8
                    && corner.to_array() == [x as f64, bottom.y as f64, z as f64]
            })
        }));
        eprintln!(
            "桥中列 ({x},{z}) 地表 {ground}，桥体 y={}..={top}, 网格数 {}",
            bottom.y,
            draw.meshes.len()
        );
    }
}
