//! 原生 Metal 通用粒子、能量光束、冷却塔白汽与监控屏特效总管线。
//!
//! 所有输入坐标均在 CPU 侧保留 `f64` 或 64 位整数，仅在编码绘制时减去当前 [`RenderOrigin`]，
//! 确保远坐标与原点重定位下特效不飘移。0 实例时零绑定、零绘制调用。

#[cfg(target_os = "macos")]
mod energy;
#[cfg(target_os = "macos")]
mod gpu;
#[cfg(target_os = "macos")]
mod monitors;
#[cfg(target_os = "macos")]
mod plume;
#[cfg(target_os = "macos")]
mod sprites;

#[cfg(any(target_os = "macos", test))]
use bytemuck::{Pod, Zeroable};
use mw_scene::voxel::energy::EnergyBeam;
use mw_scene::voxel::monitor::Monitor;
use mw_scene::voxel::particles::Particle;
#[cfg(any(target_os = "macos", test))]
use mw_scene::voxel::particles::ParticleSource;
use mw_scene::voxel::plume::Plume;

#[cfg(any(target_os = "macos", test))]
use crate::origin::RenderOrigin;
use crate::Renderer;

/// 粒子实例 `meta[2]` 中的水平贴地标志位（低 16 位保留给方块光与天空光）。
#[cfg(any(target_os = "macos", test))]
const META_FLAT_BIT: u32 = 1u32 << 16;

/// 粒子实例 GPU 布局（64 字节）。
#[cfg(any(target_os = "macos", test))]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct ParticleGpuInst {
    pub(crate) pos_size: [f32; 4],
    pub(crate) uv_rect: [f32; 4],
    pub(crate) color: [f32; 4],
    pub(crate) meta: [u32; 4],
}

/// 将 `Particle` 列表按 `origin` 压成单精度 GPU 实例切片。
#[cfg(any(target_os = "macos", test))]
pub(crate) fn pack_particles(particles: &[Particle], origin: RenderOrigin) -> Vec<ParticleGpuInst> {
    let mut out = Vec::with_capacity(particles.len());
    for p in particles {
        let local = origin.local_vec3(glam::DVec3::from_array(p.pos));
        let (kind, layer) = match p.source {
            ParticleSource::BlockTile(slot) => (0u32, u32::from(slot)),
            ParticleSource::Sprite(sprite) => (2u32, u32::from(sprite.layer())),
        };
        let packed_light = (u32::from(p.block_light) << 8)
            | u32::from(p.sky_light)
            | if p.flat { META_FLAT_BIT } else { 0 };
        out.push(ParticleGpuInst {
            pos_size: [local.x, local.y, local.z, p.current_size()],
            uv_rect: p.uv,
            color: p.current_color(),
            meta: [kind, layer, packed_light, p.spin.to_bits()],
        });
    }
    out
}

impl Renderer {
    /// 设置本帧待绘制的粒子列表；传空切片清空并跳过绘制。
    pub fn set_particles(&mut self, particles: &[Particle]) {
        self.inner.set_particles(particles);
    }

    /// 立即清空所有粒子实例。
    pub fn clear_particles(&mut self) {
        self.inner.clear_particles();
    }

    /// 当前待绘制的粒子数量。
    pub fn particle_count(&self) -> usize {
        self.inner.particle_count()
    }

    /// 设置本帧待绘制的能量光束、光球与水面蓝光（最多 64 段）。
    pub fn set_energy(&mut self, beams: &[EnergyBeam]) {
        self.inner.set_energy(beams);
    }

    /// 当前待绘制的能量光束数量。
    pub fn energy_count(&self) -> usize {
        self.inner.energy_count()
    }

    /// 更新冷却塔白汽口与淡入淡出状态。
    pub fn set_plumes(&mut self, plumes: &[Plume], dt: f32) {
        self.inner.set_plumes(plumes, dt);
    }

    /// 立即清空冷却塔白汽。
    pub fn clear_plumes(&mut self) {
        self.inner.clear_plumes();
    }

    /// 当前待绘制的白汽口数量。
    pub fn plume_count(&self) -> usize {
        self.inner.plume_count()
    }

    /// 设置本帧需要绘制的监控屏名单（位置为 64 位世界坐标）。
    pub fn set_monitors(&mut self, monitors: Vec<Monitor>) {
        self.inner.set_monitors(monitors);
    }

    /// 当前登记的监控屏数量。
    pub fn monitor_count(&self) -> usize {
        self.inner.monitor_count()
    }
}

#[cfg(target_os = "macos")]
pub(crate) use self::gpu::ParticlesFxPass;

#[cfg(test)]
mod tests {
    use super::*;
    use mw_scene::voxel::particles::ParticleSprite;

    #[test]
    fn pack_particles_preserves_far_origin_and_sprite_kind() {
        assert_eq!(std::mem::size_of::<ParticleGpuInst>(), 64);
        let far = 50_000_000_000i64;
        let origin = RenderOrigin::from_units([far.div_euclid(4096), 0]);
        let [ox, _] = origin.blocks();
        let p = Particle {
            pos: [far as f64 + 1.5, 10.0, 2.0],
            prev_pos: [far as f64 + 1.5, 10.0, 2.0],
            vel: [0.0; 3],
            age: 0.0,
            max_life: 1.0,
            size: 0.25,
            end_size: 0.25,
            color: [1.0, 0.8, 0.5, 1.0],
            source: ParticleSource::Sprite(ParticleSprite::Smoke),
            gravity: 0.0,
            drag: 0.0,
            collide: false,
            block_light: 12,
            sky_light: 15,
            spin: 0.5,
            uv: [0.0, 0.0, 1.0, 1.0],
            flat: false,
        };
        let packed = pack_particles(&[p], origin);
        assert_eq!(packed.len(), 1);
        assert!((packed[0].pos_size[0] - ((far - ox) as f32 + 1.5)).abs() < 1e-3);
        assert_eq!(packed[0].meta[0], 2);
        assert_eq!(packed[0].meta[2], (12 << 8) | 15);

        let mut flat = p;
        flat.flat = true;
        flat.source = ParticleSource::Sprite(ParticleSprite::Shadow);
        let packed_flat = pack_particles(&[flat], origin);
        assert_eq!(packed_flat[0].meta[0], 2);
        assert_eq!(
            packed_flat[0].meta[1],
            u32::from(ParticleSprite::Shadow.layer())
        );
        assert_eq!(packed_flat[0].meta[2], (1u32 << 16) | (12 << 8) | 15);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn particles_fx_wgsl_parses_flat_branch() {
        let src = include_str!("shaders/particles_fx.wgsl");
        assert!(src.contains("1u << 16u"));
        naga::front::wgsl::parse_str(src).expect("particles_fx.wgsl should parse");
    }
}
