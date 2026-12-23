//! 洒水壶：以点选的耕地为中心浇 3×3，一段时间内算湿润，不替代水源。

use super::rules::FarmHost;
use crate::{FarmSite, Pos};
use mw_crops::bio_cls_tool_later::water_area;
use mw_world::BlockPos;

/// 洒水壶物品键名。
pub const WATERING_CAN: &str = "tool_watering_can";

impl FarmHost {
    /// 这块地此刻算不算湿润。
    pub(super) fn moist(&self, pos: Pos, now: u64) -> bool {
        self.site.irrigated(pos, now).0 || self.site.raining(pos, now).0
    }

    /// 浇 `center` 周围同层的耕地；一块耕地也没有时返回 `false`。
    pub fn water_around(&mut self, center: BlockPos, now: u64) -> bool {
        let fields: Vec<BlockPos> = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| center.offset([dx, 0, dz])))
            .filter(|p| self.cell(*p).is_some())
            .collect();
        // 先结算到此刻，浇水只管以后。
        self.farm.advance(now);
        self.site.settle();
        let cells: Vec<_> = fields.iter().map(|p| [p.x, p.y, p.z]).collect();
        for (i, until) in water_area([center.x, center.y, center.z], &cells, now) {
            self.site.set_watered(fields[i], until);
        }
        !fields.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{crop_of_seed, Env, Grid};
    use mw_crops::{Block, PlotState};
    use mw_world::environment::{Environment, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS};
    use mw_world::{BlockId, Chunk, ChunkPos};

    struct Bare(Chunk);
    impl Grid for Bare {
        fn chunk(&self, _pos: ChunkPos) -> Option<&Chunk> {
            Some(&self.0)
        }
        fn is_water(&self, _block: BlockId) -> bool {
            false
        }
        fn is_opaque(&self, _block: BlockId) -> bool {
            false
        }
    }

    #[test]
    fn watering_lets_dry_crops_grow_for_ten_minutes_and_survives_a_reload() {
        let weather = WeatherRegistry::new();
        let mut clock = Environment::new(DEFAULT_DAY_MS).unwrap();
        clock.set_time_of_day(TimeOfDay::Noon.phase_ms(DEFAULT_DAY_MS));
        let view = clock.view(&weather);
        let env = Env {
            seed: 7,
            weather: &weather,
            view: &view,
        };
        let grid = Bare(Chunk::default());
        let mut host = FarmHost::new();
        let center = BlockPos::new(4, 1, 4);
        assert!(!host.water_around(center, 0), "没有耕地时浇不上");
        let outside = center.offset([2, 0, 0]);
        for p in [center, outside] {
            host.till(p, 0);
            host.plant_crop(p, crop_of_seed("seed_wheat").unwrap(), 0);
            host.refresh(&grid, env, p, 0);
        }
        let dry = |host: &FarmHost, p| {
            host.cell(p).and_then(|c| c.state) == Some(PlotState::Blocked(Block::Dry))
        };
        host.refresh(&grid, env, center, 1_000);
        assert!(dry(&host, center), "没有水源时停工");
        assert!(host.water_around(center, 1_000));
        host.refresh(&grid, env, center, 2_000);
        assert!(!dry(&host, center));
        assert!(dry(&host, outside), "三乘三之外的那块没浇到");

        let mut again = FarmHost::new();
        again.load(Some(&host.save())).unwrap();
        assert_eq!(again.site.watered(), vec![(center, 601_000)]);
    }
}
