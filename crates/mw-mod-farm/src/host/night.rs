//! 作物的光照判定：多数作物要光，喜暗作物要夜里或有顶遮天。

use super::crops::light_of_crop;
use super::light::{has_growth_light, has_open_sky};
use super::rules::{Env, FarmHost};
use super::water::Grid;
use mw_crops::bio_cls_crop_later::{light_met, Light, LightSite};
use mw_world::BlockPos;

impl FarmHost {
    /// `crop_pos` 处的作物此刻是否照得合适；耕地在它下面一格。
    pub(super) fn crop_lit(&self, grid: &dyn Grid, env: Env<'_>, crop_pos: BlockPos) -> bool {
        let soil = crop_pos.offset([0, -1, 0]);
        match self.crop_at(soil).map(|c| light_of_crop(c.id)) {
            Some(Light::Night) => light_met(
                Light::Night,
                LightSite {
                    sky_open: has_open_sky(grid, crop_pos),
                    night: env.view.is_night,
                    greenhouse_slot: false,
                },
            ),
            _ => has_growth_light(grid, crop_pos),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::crop_of_seed;
    use mw_world::environment::{Environment, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS};
    use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};

    struct One(Chunk);
    impl Grid for One {
        fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
            (pos == ChunkPos::new(0, 0, 0)).then_some(&self.0)
        }
        fn is_water(&self, _block: BlockId) -> bool {
            false
        }
        fn is_opaque(&self, block: BlockId) -> bool {
            block == BlockId(1)
        }
    }

    #[test]
    fn a_mushroom_wants_shade_or_night_and_wheat_wants_light() {
        let weather = WeatherRegistry::new();
        let mut clock = Environment::new(DEFAULT_DAY_MS).unwrap();
        clock.set_time_of_day(TimeOfDay::Noon.phase_ms(DEFAULT_DAY_MS));
        let noon = clock.view(&weather);
        clock.set_time_of_day(0);
        let night = clock.view(&weather);
        let lit = |seed: &str, view, roofed: bool| {
            let mut host = FarmHost::new();
            let soil = BlockPos::new(1, 0, 1);
            host.till(soil, 0);
            host.plant_crop(soil, crop_of_seed(seed).unwrap(), 0);
            let mut chunk = Chunk::default();
            if roofed {
                chunk.set(LocalPos::new(1, 4, 1), BlockId(1));
            }
            let env = Env {
                seed: 7,
                weather: &weather,
                view,
            };
            host.crop_lit(&One(chunk), env, soil.offset([0, 1, 0]))
        };
        assert!(!lit("seed_shroom", &noon, false));
        assert!(lit("seed_shroom", &noon, true));
        assert!(lit("seed_shroom", &night, false));
        assert!(lit("seed_wheat", &noon, false));
        assert!(!lit("seed_wheat", &noon, true));
    }
}
