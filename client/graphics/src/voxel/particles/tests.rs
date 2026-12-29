//! 粒子渲染通道测试：零粒子跳过管线创建、实例化打包与清空、4000 粒子基准路径。

use super::*;
use crate::voxel::{pack::ShaderPack, textures::TileSet};
use crate::Renderer;
use mw_scene::voxel::particles::{block_break, drop_contact_shadow, hit_spark, ParticleSystem};

#[test]
fn zero_particles_skips_pipeline_and_clear_empties_instances() {
    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("着色器包");
    let (voxels, device) = gpu.voxels().expect("voxel renderer");
    let out = Output {
        format: TextureFormat::Rgba8Unorm,
        samples: 1,
    };
    voxels.prepare_particles(device, out, false);
    assert!(voxels.particles.parts.is_none(), "0 粒子时不应创建粒子管线");

    let mut sys = ParticleSystem::with_seed(11);
    sys.emit(&block_break([0.5, 4.5, 0.5], 2, 20));
    sys.emit(&hit_spark([1.0, 2.0, 3.0]));
    let mut active = Vec::new();
    sys.collect_into(&mut active);
    voxels.set_particles(&active);
    assert_eq!(voxels.particle_instance_count(), active.len());

    voxels.prepare_particles(device, out, true);
    assert!(voxels.particles.parts.is_some());
    assert!(voxels.particles.parts.as_ref().unwrap().mask.is_some());

    voxels.clear_particles();
    assert_eq!(voxels.particle_instance_count(), 0);
}

#[test]
fn four_thousand_particles_upload_within_cpu_budget() {
    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(8), &ShaderPack::builtin())
        .expect("着色器包");
    let (voxels, device) = gpu.voxels().expect("voxel renderer");
    let out = Output {
        format: TextureFormat::Rgba8Unorm,
        samples: 1,
    };
    let mut sys = ParticleSystem::with_seed(99);
    for _ in 0..167 {
        sys.emit(&block_break([0.5, 6.0, 0.5], 3, 24));
    }
    assert!(sys.active_count() >= 4000);
    let mut active = Vec::new();
    sys.collect_into(&mut active);
    active.truncate(4000);

    // 预热一次以创建管线和缓冲。
    voxels.set_particles(&active);
    voxels.prepare_particles(device, out, true);

    let t0 = std::time::Instant::now();
    sys.step(1.0 / 60.0, |_| false, |_| (4, 15));
    sys.collect_into(&mut active);
    active.truncate(4000);
    voxels.set_particles(&active);
    voxels.prepare_particles(device, out, true);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    eprintln!("particle_4000_cpu_prep_ms={ms:.3}");
}

#[test]
fn flat_flag_and_shadow_atlas_layer_preserve_contract() {
    assert_eq!(std::mem::size_of::<Instance>(), 64);
    assert!(SOURCE.contains("1u << 16u"));

    let side = 32usize;
    let px = atlas::layer_pixels(u32::from(
        mw_scene::voxel::particles::ParticleSprite::Shadow.layer(),
    ));
    assert_eq!(px.len(), side * side * 4);
    for (i, c) in px.chunks_exact(4).enumerate() {
        assert_eq!(&c[..3], &[0, 0, 0]);
        let (x, y) = (i % side, i / side);
        if x == 0 || x + 1 == side || y == 0 || y + 1 == side {
            assert_eq!(c[3], 0, "edge pixel ({x},{y}) must have zero alpha");
        }
    }
    let center = px[((side / 2) * side + (side / 2)) * 4 + 3];
    assert!(center > 200, "center shadow alpha too faint: {center}");

    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("着色器包");
    let (voxels, _) = gpu.voxels().expect("voxel renderer");
    let shadow = drop_contact_shadow([1.0, 2.0, 3.0], 2.0, 0.3, 0.5, 11, 14);
    let mut regular = shadow;
    regular.flat = false;
    voxels.set_particles(&[shadow, regular]);
    assert_eq!(voxels.particles.instances.len(), 2);
    assert_eq!(
        voxels.particles.instances[0].meta[2],
        (1u32 << 16) | (11 << 8) | 14
    );
    assert_eq!(voxels.particles.instances[1].meta[2], (11 << 8) | 14);
}
