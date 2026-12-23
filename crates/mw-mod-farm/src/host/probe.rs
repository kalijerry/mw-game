//! 土壤探针：读一块耕地此刻的养分、湿润、光照和停工原因，不改任何状态。

use super::rules::{Env, FarmHost};
use super::site::pos_of;
use super::water::Grid;
use mw_crops::{Block, PlotState};
use mw_world::BlockPos;

/// 土壤探针物品键名。
pub const SOIL_PROBE: &str = "tool_soil_probe";

/// 作物停工的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 缺水。
    Dry,
    /// 光照不足。
    Dark,
    /// 土壤养分不够。
    Nutrient,
    /// 气候不适。
    Climate,
    /// 缺基质。
    Substrate,
}

/// 一次读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readout {
    /// 土壤养分（满 100）。
    pub nutrient: u32,
    /// 此刻算不算湿润（水源、降水或洒水壶）。
    pub moist: bool,
    /// 作物位置的光照够不够小麦这类喜光作物，种着别的作物时按它自己的要求算。
    pub lit: bool,
    /// 作物停工原因。
    pub stall: Option<Stall>,
}

impl FarmHost {
    /// 读 `pos` 处的耕地；不是登记过的耕地返回 `None`。
    pub fn probe(
        &mut self,
        grid: &dyn Grid,
        env: Env<'_>,
        pos: BlockPos,
        now: u64,
    ) -> Option<Readout> {
        self.cell(pos)?;
        self.refresh(grid, env, pos, now);
        let cell = self.cell(pos)?;
        let stall = match cell.state {
            Some(PlotState::Blocked(block)) => Some(match block {
                Block::Dry => Stall::Dry,
                Block::Dark => Stall::Dark,
                Block::Nutrient { .. } => Stall::Nutrient,
                Block::Climate(_) => Stall::Climate,
                Block::Substrate(_) => Stall::Substrate,
            }),
            _ => None,
        };
        Some(Readout {
            nutrient: cell.nutrient,
            moist: self.moist(pos_of(pos), now),
            lit: self.crop_lit(grid, env, pos.offset([0, 1, 0])),
            stall,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn a_probe_reads_moisture_and_only_answers_on_farmland() {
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
        let soil = BlockPos::new(4, 1, 4);
        assert_eq!(host.probe(&grid, env, soil, 0), None);
        host.till(soil, 0);
        let dry = host.probe(&grid, env, soil, 1_000).unwrap();
        assert!(!dry.moist && dry.lit && dry.stall.is_none());
        host.water_around(soil, 1_000);
        assert!(host.probe(&grid, env, soil, 2_000).unwrap().moist);
    }
}
