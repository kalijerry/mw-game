//! 工厂里远远就看得到的运转景象，单机直接画，联机随区块下发。

use crate::FactoryState;
use mw_mod_structure::{Facing, GYRO_FORGE_ID};
use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::{BlockAccess, BlockPos};

impl FactoryState {
    /// 每处景象和它归属的格子；联机按那一格所在的区块下发。
    pub fn spectacles(&self, world: &dyn BlockAccess) -> Vec<(BlockPos, Spectacle)> {
        let forges = self.star_forges.lit().into_iter();
        let forges = forges.map(|(at, core)| (at, Spectacle::star_forge(core)));
        let gyros = self.gyros().map(|(at, facing, running)| {
            let turn = Facing::ALL.iter().position(|f| *f == facing).unwrap_or(0) as u8;
            let gyro = Spectacle {
                kind: SpectacleKind::Gyro { turn },
                at,
                radius: 0,
                permille: if running { 1000 } else { 0 },
            };
            (at, gyro)
        });
        let plants = self.powerplants.spectacles(world).into_iter();
        let screens = self.monitor_spectacles().into_iter();
        let all = forges.chain(gyros).chain(plants.map(|s| (s.at, s)));
        let all = all.chain(self.generation.beams.iter().copied());
        all.chain(screens.map(|s| (s.at, s))).collect()
    }

    /// 成形的三轴天仪：控制器、朝向、是不是正在炼。
    pub fn gyros(&self) -> impl Iterator<Item = (BlockPos, Facing, bool)> + '_ {
        let tracked = self.structures.tracked_of(GYRO_FORGE_ID);
        tracked
            .filter(|(.., formed)| *formed)
            .map(|(at, facing, _)| {
                let reading = self.catalyst_forges.reading(at);
                (at, facing, reading.is_some_and(|r| r.running))
            })
    }
}
