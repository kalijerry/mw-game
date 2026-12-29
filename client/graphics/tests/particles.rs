//! 固定机位逐档检查最终画面。红色尘屑用精灵图集，绿色碎块用方块图集。
use glam::Vec3;
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::particles::{Particle, ParticleSource, ParticleSprite};
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::ChunkMesh;

fn wall() -> ChunkMesh {
    let mut mesh = ChunkMesh::default();
    for (x, y) in [(4., 4.), (12., 4.), (12., 12.), (4., 12.)] {
        mesh.opaque.vertices.push(ChunkVertex {
            pos: [x, y, 4.],
            normal: 4,
            u: 0,
            v: 0,
            tile: 1,
            block_light: 255,
            sky_light: 0,
            ao: 0,
            flags: 0,
        });
    }
    mesh.opaque.indices = vec![0, 1, 2, 0, 2, 3];
    mesh
}

fn particles(z: f64) -> [Particle; 2] {
    let dust = Particle {
        pos: [7.4, 8., z],
        prev_pos: [7.4, 8., z],
        vel: [0.; 3],
        age: 0.,
        max_life: 1.,
        size: 0.35,
        end_size: 0.35,
        color: [1., 0., 0., 1.],
        source: ParticleSource::Sprite(ParticleSprite::Dust),
        gravity: 0.,
        drag: 0.,
        collide: false,
        block_light: 15,
        sky_light: 15,
        spin: 0.,
        uv: [0., 0., 1., 1.],
        flat: false,
    };
    let chip = Particle {
        pos: [8.6, 8., z],
        prev_pos: [8.6, 8., z],
        color: [0., 1., 0., 1.],
        source: ParticleSource::BlockTile(2),
        ..dust
    };
    [dust, chip]
}

/// 只数明显偏红或偏绿的像素，避免把背景的明暗变化算成粒子。
fn pixels(r: &mut Renderer, particles: &[Particle]) -> [usize; 2] {
    r.voxels().unwrap().0.set_particles(particles);
    let frame = Frame {
        eye: Vec3::splat(8.).into(),
        forward: -Vec3::Z,
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 65.,
        far: 0.,
    };
    let path = std::env::temp_dir().join(format!("mw-particles-{}.png", std::process::id()));
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let png = std::fs::read(&path).expect("截图");
    let _ = std::fs::remove_file(path);
    let mut reader = png::Decoder::new(&png[..]).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    [0, 1].map(|channel| {
        data.chunks_exact(4)
            .filter(|p| p[channel].saturating_sub(p[1 - channel].max(p[2])) > 40)
            .count()
    })
}

#[test]
fn particles_are_visible_and_depth_tested_across_shader_switches() {
    let Ok(mut r) = Renderer::offscreen([128, 96], false) else {
        eprintln!("无离屏设备，跳过粒子画面对照");
        return;
    };
    let mut tiles = TileSet::placeholder(3);
    for p in tiles.layers[1].chunks_exact_mut(4) {
        p.copy_from_slice(&[0, 0, 255, 255]);
    }
    tiles.layers[2].fill(255);
    r.enable_voxels(&tiles, &ShaderPack::builtin())
        .expect("区块");
    let (v, device) = r.voxels().unwrap();
    v.upload(device, &[wall()]);

    for pack in [
        ShaderPack::fast_raster(),
        ShaderPack::builtin_low(),
        ShaderPack::builtin_medium(),
        ShaderPack::builtin_high(),
        ShaderPack::builtin_top(),
        ShaderPack::builtin(),
    ] {
        r.set_shader_pack(&pack).expect("切换光影");
        let (v, _) = r.voxels().unwrap();
        assert_eq!(v.tier(), pack.tier);
        assert_eq!(v.fast_raster(), pack.caps().fast_raster);
        assert_eq!(v.layered(), pack.tier.layered());
        let front = pixels(&mut r, &particles(6.));
        let cleared = pixels(&mut r, &[]);
        let behind = pixels(&mut r, &particles(3.));
        eprintln!(
            "{} 墙前 {front:?}，清空 {cleared:?}，墙后 {behind:?}",
            pack.origin
        );
        assert!(
            front.iter().all(|&n| n > 32),
            "{} 漏画粒子 {front:?}",
            pack.origin
        );
        assert_eq!(cleared, [0; 2], "{} 粒子残留", pack.origin);
        assert_eq!(behind, [0; 2], "{} 粒子穿墙", pack.origin);
    }
}
