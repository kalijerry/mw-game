//! D2（#4313）原生 Metal 实机集成测试：手部与光源、裂纹与漏风、粒子/光束/白汽/监控屏、
//! 附着空间/动态实体/机器部件/旋转线框及退出世界残留清理。

use glam::{DQuat, DVec3, Mat3, Quat, Vec3};
use mw_metal::hand::{HandDraw, HandImage, HandLight, HandVertex};
use mw_metal::{Coord, Renderer, TileSet};
use mw_scene::scene::crack::crack_overlay;
use mw_scene::scene::Cube;
use mw_scene::voxel::energy::EnergyBeam;
use mw_scene::voxel::monitor::Monitor;
use mw_scene::voxel::particles::{Particle, ParticleSource, ParticleSprite};
use mw_scene::voxel::parts::{PartFrame, PartInstance, PartRun};
use mw_scene::voxel::plume::Plume;
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart, Placement, RingBend, SpaceId};

use crate::helpers::{make_frame, make_hud, read_png_rgba, temp_path};

fn solid_quad_part(tex: u16, z: f32) -> MeshPart {
    let verts =
        [[0.0, 0.0, z], [2.0, 0.0, z], [2.0, 2.0, z], [0.0, 2.0, z]].map(|pos| ChunkVertex {
            pos,
            u: 0,
            v: 0,
            normal: 4,
            tile: tex,
            ao: 0,
            block_light: 12,
            sky_light: 15,
            flags: 0,
        });
    MeshPart {
        vertices: verts.to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn pixel_diff_sum(a: &[u8], b: &[u8]) -> u64 {
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| u64::from(x.abs_diff(y)))
        .sum()
}

#[test]
fn test_fx_hand_changes_pixels_and_updates_lamp() {
    let mut r = Renderer::offscreen([128, 128]).expect("offscreen");
    let frame = make_frame(Vec3::new(0.0, 0.0, 0.0), 1.0, &[]);
    let p0 = temp_path("hand-off").with_extension("png");
    let p1 = temp_path("hand-on").with_extension("png");

    let (ctx0, hud0) = make_hud([128, 128], false);
    r.draw(&frame, &ctx0, hud0, Some(&p0)).expect("draw base");

    let verts = [
        HandVertex {
            pos: [-0.4, -0.4, -1.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 1.0],
            image: 0,
        },
        HandVertex {
            pos: [0.4, -0.4, -1.0],
            normal: [0.0, 0.0, 1.0],
            uv: [1.0, 1.0],
            image: 0,
        },
        HandVertex {
            pos: [0.0, 0.4, -1.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.5, 0.0],
            image: 0,
        },
    ];
    let img = HandImage {
        width: 2,
        height: 2,
        pixels: [240, 120, 40, 255].repeat(4),
    };
    r.set_hand(Some(HandDraw {
        vertices: &verts,
        key: 7,
        images: &[img],
        view_to_world: Mat3::IDENTITY,
        light: HandLight {
            sky: 1.0,
            block: 0.8,
            sun: 1.0,
        },
    }));
    r.set_hand_lamp([100.0, 64.0, -100.0], 0.9);
    assert!(r.has_hand());
    assert_eq!(r.hand_lamp(), [100.0, 64.0, -100.0, 0.9f32 as f64]);

    let (ctx1, hud1) = make_hud([128, 128], false);
    r.draw(&frame, &ctx1, hud1, Some(&p1)).expect("draw hand");

    let (_, _, a) = read_png_rgba(&p0);
    let (_, _, b) = read_png_rgba(&p1);
    let diff = pixel_diff_sum(&a, &b);
    let _ = std::fs::remove_file(&p0);
    let _ = std::fs::remove_file(&p1);
    assert!(
        diff > 5_000,
        "hand draw must visibly alter output pixels (diff={diff})"
    );
}

#[test]
fn test_fx_cracks_breach_particles_energy_plumes_monitors_and_attached() {
    let mut r = Renderer::offscreen([128, 128]).expect("offscreen");
    let tiles = TileSet::new(4, vec![[210, 210, 210, 255].repeat(16)]);
    r.set_tiles(&tiles).expect("set tiles");

    // 远坐标 64 位附着空间 + 静态区块
    let far: Coord = 1_000_000;
    let world_mesh = ChunkMesh {
        key: [far, 0, -far],
        revision: 1,
        opaque: solid_quad_part(0, 0.0),
        translucent: MeshPart::default(),
        lamps: Vec::new(),
    };
    r.upload_chunk_mesh(&world_mesh);
    assert_eq!(r.world_chunk_count(), 1);

    let space = SpaceId(42);
    r.upload_space(
        space,
        &[ChunkMesh {
            key: [0, 0, 0],
            revision: 1,
            opaque: solid_quad_part(0, -4.0),
            translucent: MeshPart::default(),
            lamps: Vec::new(),
        }],
    );
    r.bend_space(
        space,
        RingBend {
            radius: 64.0,
            deck_half: 4.0,
            lofty: true,
        },
    );
    r.place_space(
        space,
        Placement {
            at: DVec3::new((far * 16) as f64, 0.0, (-far * 16) as f64),
            turn: DQuat::IDENTITY,
        },
        true,
    );
    assert_eq!(r.space_count(), 1);

    // 挖掘裂纹 + 漏风贴图
    assert!(!r.has_breach_texture());
    r.set_breach_texture(4, &[255, 110, 40, 220].repeat(16))
        .expect("breach tex");
    assert!(r.has_breach_texture());
    r.set_breach(&[[far * 16, 1, -far * 16 - 4]]);
    let ov =
        crack_overlay([far * 16, 1, -far * 16 - 4], 0.7, &[], None, [0.5, 1.0]).expect("crack");
    r.set_cracks(&[ov]);

    // 粒子、光束、白汽与监控屏
    let p = Particle {
        pos: [(far * 16) as f64 + 1.0, 1.0, (-far * 16) as f64 - 3.0],
        prev_pos: [(far * 16) as f64 + 1.0, 1.0, (-far * 16) as f64 - 3.0],
        vel: [0.0; 3],
        age: 0.0,
        max_life: 2.0,
        size: 0.4,
        end_size: 0.4,
        color: [1.0, 0.9, 0.6, 1.0],
        source: ParticleSource::Sprite(ParticleSprite::Smoke),
        gravity: 0.0,
        drag: 0.0,
        collide: false,
        block_light: 14,
        sky_light: 15,
        spin: 0.0,
        uv: [0.0, 0.0, 1.0, 1.0],
        flat: false,
    };
    r.set_particles(&[p]);
    r.set_energy(&[EnergyBeam {
        from: [(far * 16) as f64, 1.0, (-far * 16) as f64 - 5.0],
        to: [(far * 16) as f64 + 2.0, 3.0, (-far * 16) as f64 - 5.0],
        radius: 0.4,
        color: [0.4, 0.8, 1.0],
        flat: false,
    }]);
    r.set_plumes(
        &[Plume {
            mouth: [(far * 16) as f64, 2.0, (-far * 16) as f64 - 8.0],
            radius: 1.5,
            strength: 0.9,
        }],
        0.0,
    );
    r.set_monitors(vec![Monitor {
        cell: [far * 16 + 1, 1, -far * 16 - 4],
        face: 2,
        tile: [0, 0, 1, 1],
        camera: [far * 16, 2, -far * 16],
        look: 2,
        range: 24,
        live: true,
    }]);

    // 动态实体、部件实例与旋转线框
    r.set_dynamic_meshes(&[ChunkMesh {
        key: [far, 0, -far],
        revision: 2,
        opaque: solid_quad_part(0, -3.5),
        translucent: MeshPart::default(),
        lamps: Vec::new(),
    }]);
    r.set_unseen_meshes(std::slice::from_ref(&world_mesh));
    r.set_part_shapes(&[solid_quad_part(0, 0.0)]);
    assert!(r.has_part_shapes());
    r.set_parts(&PartFrame {
        instances: vec![PartInstance {
            rows: [
                [1.0, 0.0, 0.0, (far * 16) as f64 - 1.0],
                [0.0, 1.0, 0.0, 0.5],
                [0.0, 0.0, 1.0, (-far * 16) as f64 - 5.0],
            ],
            light: [200, 255],
        }],
        runs: vec![PartRun {
            shape: 0,
            first: 0,
            hidden: 0,
            casts: 1,
            count: 1,
        }],
        order: 1,
    });
    r.set_turned(&[(
        Cube {
            center: [(far * 16) as f64 + 0.5, 1.0, (-far * 16) as f64 - 3.0],
            size: [0.6, 0.6, 0.6],
            color: 0xffaa22,
            glow: 0.8,
        },
        Quat::from_rotation_y(0.4),
    )]);

    let eye = Vec3::new((far * 16) as f32 + 1.0, 1.0, (-far * 16) as f32);
    let mut frame = make_frame(Vec3::ZERO, 2.5, &[]);
    frame.eye = DVec3::new((far * 16) as f64 + 1.0, 1.0, (-far * 16) as f64);
    let _ = eye;
    let out_png = temp_path("world-fx-all").with_extension("png");
    let (ctx, hud) = make_hud([128, 128], false);
    r.draw(&frame, &ctx, hud, Some(&out_png))
        .expect("draw all fx");
    let (w, h, px) = read_png_rgba(&out_png);
    let _ = std::fs::remove_file(&out_png);
    assert_eq!((w, h), (128, 128));
    assert_eq!(px.len(), 128 * 128 * 4);

    // 退出清理残留，同时保留已加载世界区块、附着空间与漏风贴图
    r.clear_world_residuals();
    assert!(!r.has_hand());
    assert_eq!(r.hand_lamp(), [0.0; 4]);
    assert_eq!(r.particle_count(), 0);
    assert_eq!(r.energy_count(), 0);
    assert_eq!(r.plume_count(), 0);
    assert_eq!(r.monitor_count(), 0);
    assert_eq!(r.dynamic_mesh_count(), 0);
    assert_eq!(r.turned_count(), 0);
    assert_eq!(r.world_chunk_count(), 1);
    assert_eq!(r.space_count(), 1);
    assert!(r.has_breach_texture());

    r.hide_space(space);
    r.remove_space_chunk(space, [0, 0, 0]);
    r.remove_space(space);
    assert_eq!(r.space_count(), 0);
}
