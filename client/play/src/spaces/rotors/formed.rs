//! 现在有哪些巨构成形了：单机问工厂，联机看服务端说的。

use super::{Giant, GYRO_FORGE, STAR_FORGE};
use crate::game::VoxelGame;
use mw_mod_structure::Facing;
use mw_world::spectacle::{Spectacle, SpectacleKind};

impl VoxelGame {
    /// 每帧走路之前调用：会转的部分跟上成形的巨构和这一刻的角度。
    pub(in crate::spaces) fn turn_rotors(&mut self, now_ms: u64) {
        let factory = self.dim.simulation.state().factory.as_ref();
        let mut forges = match &self.dim.spaces.told {
            Some(told) => told.forges.clone(),
            None => factory.map_or_else(Vec::new, |f| f.star_forges.formed()),
        };
        // 走远以后控制器没载入，工厂那边可能不知道它，照环上记的来算。
        let world = self.dim.streamer.world();
        for (at, facing) in self.dim.spaces.whole_forges() {
            if !world.is_loaded(at.chunk()) && !forges.iter().any(|(p, _)| *p == at) {
                forges.push((at, facing));
            }
        }
        let forges = forges.into_iter().map(|(at, facing)| Giant {
            kind: STAR_FORGE,
            at,
            facing,
        });
        let formed: Vec<Giant> = forges.chain(self.formed_gyros()).collect();
        let host = &mut self.dim.spaces;
        let slots = host.painter.slots();
        host.rotors.follow(&formed, now_ms, &self.registry, slots);
    }

    /// 成形的三轴天仪。联机时看服务端随区块发来的景象。
    fn formed_gyros(&self) -> Vec<Giant> {
        let giant = |at, facing| Giant {
            kind: GYRO_FORGE,
            at,
            facing,
        };
        if let Some(life) = &self.remote_life {
            let seen = life.spectacles.values().flatten();
            let gyro = |s: &Spectacle| match s.kind {
                SpectacleKind::Gyro { turn } => {
                    Some(giant(s.at, Facing::ALL[usize::from(turn % 4)]))
                }
                _ => None,
            };
            return seen.filter_map(gyro).collect();
        }
        let factory = self.dim.simulation.state().factory.as_ref();
        let gyros = factory.into_iter().flat_map(|f| f.gyros());
        gyros.map(|(at, facing, _)| giant(at, facing)).collect()
    }
}
