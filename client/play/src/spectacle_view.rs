//! 要画的大型设备景象：单机读本机工厂，联机读各区块下发的。

use crate::VoxelGame;
use mw_scene::voxel::energy::{self, EnergyBeam};
use mw_scene::voxel::monitor::Monitor;
use mw_scene::voxel::plume::Plume;
use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::{BlockPos, ChunkPos};

/// 一台唱片机供音频、粒子与准星提示消费的只读状态视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JukeboxView {
    /// 唱片机世界坐标（64 位 `Coord`）。
    pub pos: BlockPos,
    /// 当前曲目编号（0 为无，1..=15 对应比较器信号）。
    pub track: u8,
    /// 下一首预告曲目编号（0 为无，1..=15）。
    pub next: u8,
    /// 是否正在播放。
    pub playing: bool,
    /// 当前曲目开始播放的游戏时刻（毫秒）。
    pub start_ms: u64,
    /// 音频可听距离（格）。
    pub radius: u8,
}

/// 三轴天仪炉心的光，按控制器的位置和朝向定炉心在哪。
#[cfg(feature = "factory")]
fn gyro_beams(controller: mw_world::BlockPos, turn: u8) -> Vec<EnergyBeam> {
    use mw_mod_structure::{Facing, GYRO_FORGE_CORE};
    let facing = Facing::ALL[usize::from(turn % 4)];
    let core = controller.offset(facing.rotate(GYRO_FORGE_CORE));
    energy::gyro_forge([core.x, core.y, core.z].map(i64::from))
}

impl VoxelGame {
    /// 记下联机区块里的景象，空表表示这里没有了。
    pub fn set_remote_spectacles(&mut self, pos: ChunkPos, seen: Vec<Spectacle>) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        if seen.is_empty() {
            state.spectacles.remove(&pos);
        } else {
            state.spectacles.insert(pos, seen);
        }
    }

    /// 这一帧的能量光球、光束、池水蓝光，和冷却塔白汽。停着的汽口也列出，浓淡为 0。
    pub fn spectacles(&self) -> (Vec<EnergyBeam>, Vec<Plume>) {
        let (mut beams, mut plumes) = (Vec::new(), Vec::new());
        for s in self.seen_spectacles() {
            let at = [s.at.x, s.at.y, s.at.z];
            let (radius, strength) = (f32::from(s.radius), f32::from(s.permille) / 1000.);
            match s.kind {
                SpectacleKind::StarForge => beams.extend(energy::star_forge(at)),
                SpectacleKind::PoolGlow => beams.extend(energy::pool_glow(at, radius, strength)),
                SpectacleKind::Plume => plumes.push(Plume {
                    mouth: at.map(|v| v as f64 + 0.5),
                    radius,
                    strength,
                }),
                // 这两种是立体造型，见 `rig_stands/spectacles.rs`。
                SpectacleKind::Rotor { .. } | SpectacleKind::RefuelBridge { .. } => {}
                // 转动的三道环见 `spaces/rotors.rs`。
                SpectacleKind::Gyro { turn } => {
                    #[cfg(feature = "factory")]
                    if s.permille > 0 {
                        beams.extend(gyro_beams(s.at, turn));
                    }
                    #[cfg(not(feature = "factory"))]
                    let _ = turn;
                }
                SpectacleKind::Beam { axis } => {
                    beams.push(energy::relay_beam(at, axis, radius, strength));
                }
                // 监控屏见 [`VoxelGame::monitors`]。
                SpectacleKind::Monitor { .. } | SpectacleKind::Jukebox { .. } => {}
            }
        }
        (beams, plumes)
    }

    /// 这一帧正在放探头画面的监控屏。
    pub fn monitors(&self) -> Vec<Monitor> {
        let seen = self.seen_spectacles().into_iter();
        seen.filter_map(|s| match s.kind {
            SpectacleKind::Monitor {
                face,
                cell,
                camera,
                look,
            } => Some(Monitor {
                cell: [s.at.x, s.at.y, s.at.z].map(i64::from),
                face,
                tile: cell,
                camera: [camera.x, camera.y, camera.z].map(i64::from),
                look,
                range: s.radius,
                live: s.permille > 0,
            }),
            _ => None,
        })
        .collect()
    }

    /// 正在播放或带曲目预览的唱片机。
    pub fn active_jukeboxes(&self) -> Vec<JukeboxView> {
        self.seen_spectacles()
            .into_iter()
            .filter_map(|s| match s.kind {
                SpectacleKind::Jukebox {
                    track,
                    next,
                    playing,
                    start_ms,
                } => Some(JukeboxView {
                    pos: s.at,
                    track,
                    next,
                    playing,
                    start_ms,
                    radius: s.radius,
                }),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn seen_spectacles(&self) -> Vec<Spectacle> {
        if let Some(state) = &self.remote_life {
            return state.spectacles.values().flatten().copied().collect();
        }
        #[cfg(feature = "factory")]
        {
            let state = self.dim.simulation.state();
            if let Some(factory) = state.factory.as_ref() {
                let seen = factory.spectacles(self.dim.streamer.world()).into_iter();
                // 读档时就在远处的熔星炉，工厂还没认出它。
                let was_lit = |at| factory.star_forges.was_lit(at);
                let away = self.dim.spaces.lit_afar(was_lit).into_iter();
                let away = away.map(Spectacle::star_forge);
                return seen.map(|(_, s)| s).chain(away).collect();
            }
        }
        Vec::new()
    }
}
