//! 掉落物专用粒子预设与贴地柔和接触阴影构造。
//!
//! 只生成纯 CPU 表现数据（[`EmitterSpec`] 与瞬态 [`Particle`]），不依赖窗口或 GPU。

use super::{EmitterShape, EmitterSpec, Particle, ParticleSource, ParticleSprite};

/// 接触阴影相对支撑面的抬高偏移（格），避免与方块顶面产生深度冲突。
const SHADOW_Y_OFFSET: f64 = 0.012;

/// 掉落物落地冲击微尘发射器；按 `tile` 取色，强度钳制到合理区间。
pub fn drop_landing_dust(origin: [f64; 3], strength: f32, tile: u16) -> EmitterSpec {
    let s = if strength.is_finite() {
        strength.clamp(0.25, 2.5)
    } else {
        0.5
    };
    EmitterSpec {
        origin,
        shape: EmitterShape::Box([0.16, 0.04, 0.16]),
        count: (3.0 + 4.0 * s).round().clamp(3.0, 12.0) as u32,
        vel_min: [-0.9 * s, 0.25 * s, -0.9 * s],
        vel_max: [0.9 * s, 0.9 * s, 0.9 * s],
        life_min: 0.22,
        life_max: 0.48,
        size_min: 0.03,
        size_max: 0.06,
        end_size_scale: 0.45,
        color: [0.92, 0.92, 0.92, 0.85],
        source: ParticleSource::BlockTile(tile),
        gravity: 0.8,
        drag: 2.2,
        collide: true,
        uv_chip: true,
    }
}

/// 掉落物拾取瞬间的柔和闪光粒子预设。
///
/// `_tile` 保留与 `DropFxCue::PickupSparkle` 对齐的贴图槽位参数（后续如需取色可直接接入）。
pub fn drop_pickup_sparkle(origin: [f64; 3], _tile: u16) -> EmitterSpec {
    EmitterSpec {
        origin,
        shape: EmitterShape::Sphere(0.18),
        count: 6,
        vel_min: [-0.8, 0.5, -0.8],
        vel_max: [0.8, 1.8, 0.8],
        life_min: 0.2,
        life_max: 0.42,
        size_min: 0.045,
        size_max: 0.085,
        end_size_scale: 0.15,
        color: [1.0, 0.95, 0.72, 0.95],
        source: ParticleSource::Sprite(ParticleSprite::Spark),
        gravity: -0.15,
        drag: 2.4,
        collide: false,
        uv_chip: false,
    }
}

/// 两堆掉落物合并时的轻弹闪粒预设。
pub fn drop_merge_pop(origin: [f64; 3]) -> EmitterSpec {
    EmitterSpec {
        origin,
        shape: EmitterShape::Sphere(0.16),
        count: 5,
        vel_min: [-1.1, 0.4, -1.1],
        vel_max: [1.1, 1.4, 1.1],
        life_min: 0.18,
        life_max: 0.36,
        size_min: 0.04,
        size_max: 0.075,
        end_size_scale: 0.2,
        color: [0.96, 0.98, 1.0, 0.9],
        source: ParticleSource::Sprite(ParticleSprite::Spark),
        gravity: 0.25,
        drag: 2.6,
        collide: false,
        uv_chip: false,
    }
}

/// 构造水平贴地柔和接触阴影瞬态粒子。
///
/// 固定 `flat = true`、`age = 0.0`、`max_life = 1.0` 以避免 [`Particle::current_color`]
/// 按寿命衰减不透明度；高度固定为 `ground_y + 0.012`。光照参数范围为 `0..=15`。
pub fn drop_contact_shadow(
    pos: [f64; 3],
    ground_y: f64,
    radius: f32,
    alpha: f32,
    block_light: u8,
    sky_light: u8,
) -> Particle {
    let r = if radius.is_finite() {
        radius.max(0.0)
    } else {
        0.0
    };
    let a = if alpha.is_finite() {
        alpha.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let at = [pos[0], ground_y + SHADOW_Y_OFFSET, pos[2]];
    Particle {
        pos: at,
        prev_pos: at,
        vel: [0.0; 3],
        age: 0.0,
        max_life: 1.0,
        size: r,
        end_size: r,
        color: [0.0, 0.0, 0.0, a],
        source: ParticleSource::Sprite(ParticleSprite::Shadow),
        gravity: 0.0,
        drag: 0.0,
        collide: false,
        block_light: block_light.min(15),
        sky_light: sky_light.min(15),
        spin: 0.0,
        uv: [0.0, 0.0, 1.0, 1.0],
        flat: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::particles::{ParticleLevel, ParticleSystem};

    #[test]
    fn contact_shadow_is_flat_grounded_and_unattenuated() {
        let far = 99_999_989_760.25_f64;
        let s = drop_contact_shadow([far, 65.4, -far], 64.0, 0.28, 0.42, 12, 20);
        assert!(s.flat);
        assert_eq!(s.source, ParticleSource::Sprite(ParticleSprite::Shadow));
        assert_eq!(s.age, 0.0);
        assert_eq!(s.max_life, 1.0);
        assert_eq!(s.pos[0], far);
        assert_eq!(s.pos[2], -far);
        assert!((s.pos[1] - 64.012).abs() < 1e-12);
        assert_eq!(s.current_color(), [0.0, 0.0, 0.0, 0.42]);
        assert_eq!(s.current_size(), 0.28);
        assert_eq!((s.block_light, s.sky_light), (12, 15));
    }

    #[test]
    fn drop_contact_shadow_sanitizes_non_finite_inputs() {
        let s = drop_contact_shadow([0.0, 2.0, 0.0], 1.0, f32::NAN, f32::INFINITY, 30, 0);
        assert_eq!(s.current_size(), 0.0);
        assert_eq!(s.current_color()[3], 0.0);
        assert_eq!(s.block_light, 15);
    }

    #[test]
    fn drop_cue_presets_emit_expected_sources_and_respect_off_level() {
        let mut sys = ParticleSystem::new(64, 7);
        sys.emit(&drop_landing_dust([0.5, 4.0, 0.5], 1.0, 9));
        let dust_n = sys.active_count();
        assert!((3..=12).contains(&dust_n));
        assert!(sys
            .active()
            .all(|p| p.source == ParticleSource::BlockTile(9) && !p.flat));

        sys.clear();
        sys.emit(&drop_pickup_sparkle([0.5, 4.5, 0.5], 9));
        assert_eq!(sys.active_count(), 6);
        assert!(sys
            .active()
            .all(|p| p.source == ParticleSource::Sprite(ParticleSprite::Spark)));

        sys.clear();
        sys.emit(&drop_merge_pop([0.5, 4.2, 0.5]));
        assert_eq!(sys.active_count(), 5);
        assert!(sys
            .active()
            .all(|p| p.source == ParticleSource::Sprite(ParticleSprite::Spark)));

        sys.set_level(ParticleLevel::Off);
        sys.emit(&drop_landing_dust([0.5, 4.0, 0.5], 1.5, 9));
        assert_eq!(sys.active_count(), 0);
    }
}
