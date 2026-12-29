//! 桌面端粒子宿主对掉落物微尘/闪光提示与瞬态贴地接触阴影的接入方法。

use super::ParticleHost;
use mw_scene::voxel::drops::DropFxCue;
use mw_scene::voxel::particles::{
    drop_landing_dust, drop_merge_pop, drop_pickup_sparkle, Particle, ParticleLevel,
};

impl ParticleHost {
    /// 消费掉落物表现提示并按粒子密度档位发射落地微尘、拾取闪光或合并轻弹。
    ///
    /// 当粒子密度设为 `Off` 时直接忽略，不发射任何粒子。
    pub fn emit_drop_cues(&mut self, cues: &[DropFxCue]) {
        if self.sys.level() == ParticleLevel::Off {
            return;
        }
        for cue in cues {
            match cue {
                DropFxCue::LandingDust {
                    pos,
                    strength,
                    tile,
                } => self.sys.emit(&drop_landing_dust(*pos, *strength, *tile)),
                DropFxCue::PickupSparkle { pos, tile } => {
                    self.sys.emit(&drop_pickup_sparkle(*pos, *tile));
                }
                DropFxCue::MergePop { pos } => self.sys.emit(&drop_merge_pop(*pos)),
            }
        }
    }

    /// 覆盖本帧待拼接的掉落物接触阴影（瞬态数据，不入环形缓冲且不跨帧累积）。
    ///
    /// 当粒子密度设为 `Off` 时直接忽略并清空缓存；否则在下次
    /// [`Self::ingest_and_step`] 末尾拼入渲染切片并清空待拼列表，使 wgpu 与 Metal
    /// 双端读到同一份瞬态阴影且零残留。
    pub fn set_drop_shadows(&mut self, shadows: Vec<Particle>) {
        if self.sys.level() == ParticleLevel::Off {
            self.drop_shadows.clear();
            return;
        }
        self.drop_shadows = shadows;
    }
}

#[cfg(all(test, feature = "factory"))]
mod tests {
    use super::*;
    use mw_scene::voxel::particles::{drop_contact_shadow, ParticleSprite};
    use mw_ui::settings::ParticleDensity;

    #[test]
    fn drop_shadows_append_transiently_and_clear_on_next_frame_or_off() {
        let game = crate::test_game::blank(&Default::default());
        let mut host = ParticleHost::default();
        let s1 = drop_contact_shadow([1.0, 2.0, 3.0], 2.0, 0.25, 0.4, 8, 15);
        let s2 = drop_contact_shadow([4.0, 2.0, 5.0], 2.0, 0.30, 0.5, 9, 15);

        // 连续覆盖不累积。
        host.set_drop_shadows(vec![s1]);
        host.set_drop_shadows(vec![s2]);
        host.ingest_and_step(&game, &[], 1.0 / 60.0);
        assert_eq!(host.active_count(), 0);
        assert_eq!(host.scratch.len(), 1);
        assert_eq!(host.scratch[0].pos, s2.pos);
        assert!(host.scratch[0].flat);
        assert_eq!(
            host.scratch[0].source,
            mw_scene::voxel::particles::ParticleSource::Sprite(ParticleSprite::Shadow)
        );

        // 下一帧未再提交则无残留。
        host.ingest_and_step(&game, &[], 1.0 / 60.0);
        assert!(host.scratch.is_empty());

        // Off 档位忽略并清空。
        host.set_drop_shadows(vec![s1]);
        host.set_density(ParticleDensity::Off);
        host.ingest_and_step(&game, &[], 1.0 / 60.0);
        assert!(host.scratch.is_empty());
        host.set_drop_shadows(vec![s2]);
        host.ingest_and_step(&game, &[], 1.0 / 60.0);
        assert!(host.scratch.is_empty());
    }

    #[test]
    fn drop_cues_emit_and_respect_density_levels() {
        let game = crate::test_game::blank(&Default::default());
        let mut host = ParticleHost::default();
        let cues = [
            DropFxCue::LandingDust {
                pos: [0.5, 4.0, 0.5],
                strength: 1.0,
                tile: 3,
            },
            DropFxCue::PickupSparkle {
                pos: [1.5, 4.5, 0.5],
                tile: 3,
            },
            DropFxCue::MergePop {
                pos: [2.5, 4.2, 0.5],
            },
        ];

        host.emit_drop_cues(&cues);
        let all_n = host.active_count();
        assert!(all_n > 10);
        host.ingest_and_step(&game, &[], 1.0 / 60.0);
        assert_eq!(host.scratch.len(), all_n);

        host.clear();
        host.set_density(ParticleDensity::Reduced);
        host.emit_drop_cues(&cues);
        let reduced_n = host.active_count();
        assert!(reduced_n > 0 && reduced_n < all_n);

        host.set_density(ParticleDensity::Off);
        host.emit_drop_cues(&cues);
        assert_eq!(host.active_count(), 0);
        host.ingest_and_step(&game, &[], 1.0 / 60.0);
        assert!(host.scratch.is_empty());
    }
}
