//! F3 调试面板要显示的世界信息：准星方块的名称、天光和方块光、地貌带与天气。只读。

use crate::game::VoxelGame;
use mw_player::CellVec;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::climate::{Biome, ClimateSource, LatticeClimate};

/// 一格的光照，各 0 到 15。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightLevels {
    pub sky: u8,
    pub block: u8,
}

/// 把一格的光照字节拆成天光（高四位）和方块光（低四位）。
pub fn unpack_light(byte: u8) -> LightLevels {
    LightLevels {
        sky: byte >> 4,
        block: byte & 0x0f,
    }
}

fn biome_id(biome: Biome) -> &'static str {
    match biome {
        Biome::Tundra => "tundra",
        Biome::Taiga => "taiga",
        Biome::Scrub => "scrub",
        Biome::Meadow => "meadow",
        Biome::Highland => "highland",
        Biome::Riverbank => "riverbank",
        Biome::Wetland => "wetland",
        Biome::RedSand => "red_sand",
        Biome::SteamForest => "steam_forest",
        Biome::SnowRidge => "snow_ridge",
        Biome::GravelFlat => "gravel_flat",
        Biome::LavenderHills => "lavender_hills",
        Biome::FlowerPlain => "flower_plain",
        Biome::Redwood => "redwood",
        Biome::Rainforest => "rainforest",
        Biome::Grove => "grove",
        Biome::BirchForest => "birch_forest",
        Biome::GoldenWood => "golden_wood",
    }
}

impl VoxelGame {
    /// 准星方块的注册名（如 `base:stone`）；区块没加载返回 `None`。
    pub fn block_name_at(&self, cell: CellVec) -> Option<String> {
        let id = self.block(BlockPos::new(cell.x, cell.y, cell.z))?;
        Some(self.registry().def(id)?.name.clone())
    }

    /// 某格的光照；区块或光照数据没加载返回 `None`。
    pub fn light_at(&self, cell: CellVec) -> Option<LightLevels> {
        let pos = BlockPos::new(cell.x, cell.y, cell.z);
        let data = self.dim.streamer.world().light_chunk(pos.chunk())?;
        Some(unpack_light(data[pos.local().index()]))
    }

    /// 地表按哪个种子生成：联机以服务端给的为准。
    pub(crate) fn land_seed(&self) -> i64 {
        self.remote_seed().unwrap_or_else(|| self.seed())
    }

    /// 按当前世界种子与气候格网确定性采样 `cell`（仅水平 `x`/`z`）处的地貌带标识。
    pub fn biome_name_at(&self, cell: CellVec) -> Option<&'static str> {
        let climate = LatticeClimate::default();
        let biome = climate.biome(self.land_seed(), cell.x, cell.z);
        Some(biome_id(biome))
    }

    /// `cell` 处生态的中文名，小地图下方显示。
    pub fn biome_label_at(&self, cell: CellVec) -> &'static str {
        if !self.active_dimension().is_main() {
            return "外域";
        }
        let climate = LatticeClimate::default();
        climate.biome(self.land_seed(), cell.x, cell.z).name_zh()
    }

    /// 当前生效的天气标识（如 `base:clear`）。
    pub fn weather_id(&self) -> String {
        self.environment_view().weather
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::PackConfig;
    use mw_stream::StreamConfig;
    use mw_world::environment::{Environment, WeatherRegistry, WEATHER_RAIN};
    use mw_world::{Chunk, ChunkPos, ChunkSource};
    use std::sync::Arc;

    struct Empty;
    impl ChunkSource for Empty {
        fn generate(&self, _: ChunkPos) -> Chunk {
            Chunk::default()
        }
    }

    fn test_game() -> VoxelGame {
        VoxelGame::open_remote(
            &Default::default(),
            Arc::new(Empty),
            glam::Vec3::ZERO,
            StreamConfig {
                radius_h: 1,
                radius_v: 1,
                threads: 1,
                lod: Vec::new(),
                ..StreamConfig::default()
            },
            PackConfig::default(),
        )
        .unwrap()
    }

    #[test]
    fn light_byte_splits_into_sky_and_block() {
        assert_eq!(unpack_light(0xf3), LightLevels { sky: 15, block: 3 });
        assert_eq!(unpack_light(0x00), LightLevels { sky: 0, block: 0 });
    }

    #[test]
    fn biome_lookup_is_deterministic_and_ignores_y() {
        let mut g1 = test_game();
        let mut g2 = test_game();
        g1.set_remote_far(Some((42, 1, false)));
        g2.set_remote_far(Some((42, 1, false)));
        let p = CellVec::new(128, 64, -96);
        let b1 = g1.biome_name_at(p);
        let b2 = g2.biome_name_at(CellVec::new(128, 12, -96));
        assert!(b1.is_some());
        assert_eq!(b1, b2);
        let climate = LatticeClimate::default();
        assert_eq!(b1, Some(biome_id(climate.biome(42, 128, -96))));
    }

    #[test]
    fn weather_id_tracks_environment_state() {
        let mut g = test_game();
        assert_eq!(g.weather_id(), "base:clear");
        let day_length_ms = g.environment_view().day_length_ms;
        let mut env = Environment::new(day_length_ms).unwrap();
        env.set_weather(WEATHER_RAIN, &WeatherRegistry::new())
            .unwrap();
        g.apply_remote_wildlife(1, 1, env, []);
        assert_eq!(g.weather_id(), "base:rain");
    }
}
