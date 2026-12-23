//! 轨道大环、熔星炉外环、太空漫步与邻近发射场的只读星航 HUD 遥测快照。
//!
//! 汇总 `mw-ring`、`mw-space-walk`、`mw-physics` 与 `mw-factory-host` 为纯值快照，
//! 供 `mw-desktop` 零玩法依赖渲染；普通地表且无活跃发射场时返回 `None`（零绘制、零占位）。

use crate::game::VoxelGame;
use mw_physics::DEFAULT_BASE_GRAVITY;
use std::f32::consts::{PI, TAU};

const LAUNCH_HUD_RANGE: f64 = 192.0;
const DOCK_BEARING_RANGE: f32 = 512.0;
const SEA_LEVEL_KPA: f32 = 101.3;

/// 星航 HUD 所处的环境模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceHudMode {
    /// 真空/轨道旋转大环。
    OrbitalRing,
    /// 行星重力场内的熔星炉维修环。
    ForgeRing,
    /// 太空漫步或低重力轨道维度。
    SpaceWalk,
    /// 普通地表邻近活跃发射场。
    LaunchSite,
}

/// 顶部环周方位标尺上的附近停靠点方向项。
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceDockBearing {
    /// 停靠点显示名语言键。
    pub name_key: &'static str,
    /// 相对当前朝向的偏角（弧度，`-π..=π`，正值为右）。
    pub rel_rad: f32,
    /// 水平距离（格）。
    pub distance: f32,
    /// 所在巨构是否通电。
    pub powered: bool,
}

/// 邻近发射场与轨道载荷状态芯片快照。
#[derive(Clone, Debug, PartialEq)]
pub struct LaunchHudChip {
    /// 阶段名称语言键。
    pub phase_key: &'static str,
    /// 倒计时或当前阶段剩余秒数（无倒计时时为 `None`）。
    pub countdown_sec: Option<f32>,
    /// 推进剂加注进度（`0.0..=1.0`）。
    pub fuel_ratio: f32,
    /// 是否处于人工等待放行态。
    pub held: bool,
    /// 目标轨道停靠点语言键。
    pub target_dock_key: Option<&'static str>,
}

/// 星航平视 HUD 的全量只读遥测快照。
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceHudView {
    /// 当前星航环境模式。
    pub mode: SpaceHudMode,
    /// 环周方位弧度（`0..2π`）；大环按沿环坐标换算，太空漫步取航向角。
    pub azimuth_rad: f32,
    /// 所在大环沿环坐标与总周长（格）；非大环为 `None`。
    pub ring_u: Option<(f32, f32)>,
    /// 附近停靠点相对方位（按距离升序，至多 4 个）。
    pub nearby_docks: Vec<SpaceDockBearing>,
    /// 当前感受向心/环境重力倍率（`1.00` 为标准重力）。
    pub gravity_g: f32,
    /// 是否处于失重/微重力态（`< 0.05 g`）。
    pub zero_g: bool,
    /// 是否启用磁力靴/安全绳约束。
    pub mag_boots: bool,
    /// 是否处于真空环境。
    pub vacuum: bool,
    /// 太空服供氧占比（`0.0..=1.0`）。
    pub oxygen_ratio: f32,
    /// 当前舱压或气压读数（kPa）。
    pub pressure_kpa: f32,
    /// 邻近活跃发射场状态摘要。
    pub launch: Option<LaunchHudChip>,
}

fn is_space_dimension(slug: &str) -> bool {
    let lower = slug.to_ascii_lowercase();
    lower.contains("space") || lower.contains("orbit") || lower.contains("ring")
}

fn wrap_pi(rad: f32) -> f32 {
    (rad + PI).rem_euclid(TAU) - PI
}

impl VoxelGame {
    /// 采样本帧轨道大环、太空漫步或邻近活跃发射场的只读星航 HUD 快照。
    ///
    /// 玩家身处普通地表/下界维度且邻近无活跃发射场时返回 `None`，保证前端严格零绘制。
    #[must_use]
    pub fn space_hud_view(&self) -> Option<SpaceHudView> {
        let on_ring = self
            .on_space()
            .and_then(|(key, pos)| Some((key, pos, self.ring_shape(key)?)));
        let dim_slug = self.active_dimension_slug();
        let dim_g = (self.active_gravity().magnitude() / DEFAULT_BASE_GRAVITY) as f32;
        let in_space_dim = is_space_dimension(&dim_slug) || dim_g < 0.45;
        let nearby_docks = self.space_dock_bearings();
        let launch = self.nearby_launch_chip(nearby_docks.first().map(|d| d.name_key));
        if on_ring.is_none() && !in_space_dim && launch.is_none() {
            return None;
        }
        let vitals = self.vitals_view();
        let oxygen_ratio = if vitals.max_air_ms > 0 {
            (vitals.air_ms as f32 / vitals.max_air_ms as f32).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if let Some((key, inner_pos, shape)) = on_ring {
            return Some(self.ring_hud_view(
                key,
                inner_pos.x as f32,
                shape.around() as f32,
                dim_g,
                oxygen_ratio,
                nearby_docks,
                launch,
            ));
        }
        let yaw = self.player.look.yaw.rem_euclid(TAU);
        if in_space_dim {
            let vacuum = dim_g < 0.15 || is_space_dimension(&dim_slug);
            let pressure_kpa = if vacuum {
                SEA_LEVEL_KPA * oxygen_ratio
            } else {
                SEA_LEVEL_KPA * (0.4 + 0.6 * dim_g.min(1.0))
            };
            return Some(SpaceHudView {
                mode: SpaceHudMode::SpaceWalk,
                azimuth_rad: yaw,
                ring_u: None,
                nearby_docks,
                gravity_g: dim_g.max(0.0),
                zero_g: dim_g < 0.05,
                mag_boots: self.ring_constraint().is_some(),
                vacuum,
                oxygen_ratio,
                pressure_kpa,
                launch,
            });
        }
        Some(SpaceHudView {
            mode: SpaceHudMode::LaunchSite,
            azimuth_rad: yaw,
            ring_u: None,
            nearby_docks,
            gravity_g: dim_g.max(0.0),
            zero_g: false,
            mag_boots: false,
            vacuum: false,
            oxygen_ratio,
            pressure_kpa: SEA_LEVEL_KPA,
            launch,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn ring_hud_view(
        &self,
        key: mw_space_store::SpaceKey,
        u_raw: f32,
        around_raw: f32,
        dim_g: f32,
        oxygen_ratio: f32,
        nearby_docks: Vec<SpaceDockBearing>,
        launch: Option<LaunchHudChip>,
    ) -> SpaceHudView {
        let vacuum = self.is_ring_vacuum(key);
        let readout = self.ring_readout(key);
        let around = around_raw.max(1.0);
        let u = u_raw.rem_euclid(around);
        let gravity_g = readout
            .as_ref()
            .map(|r| {
                let load = (r.normal_load_per_mass.abs() / DEFAULT_BASE_GRAVITY) as f32;
                if load > 0.005 {
                    load
                } else if vacuum {
                    0.0
                } else {
                    dim_g
                }
            })
            .unwrap_or(if vacuum { 0.0 } else { dim_g });
        SpaceHudView {
            mode: if vacuum {
                SpaceHudMode::OrbitalRing
            } else {
                SpaceHudMode::ForgeRing
            },
            azimuth_rad: (u / around) * TAU,
            ring_u: Some((u, around)),
            nearby_docks,
            gravity_g,
            zero_g: gravity_g < 0.05,
            mag_boots: readout.as_ref().is_some_and(|r| r.constrained),
            vacuum,
            oxygen_ratio,
            pressure_kpa: if vacuum {
                SEA_LEVEL_KPA * (0.15 + 0.85 * oxygen_ratio)
            } else {
                SEA_LEVEL_KPA
            },
            launch,
        }
    }

    fn space_dock_bearings(&self) -> Vec<SpaceDockBearing> {
        let (me, yaw) = (self.player.body.pos, self.player.look.yaw);
        let mut out: Vec<SpaceDockBearing> = self
            .docks()
            .into_iter()
            .filter_map(|d| {
                let (dx, dz) = (d.feet.x - me.x as f32, d.feet.z - me.z as f32);
                let distance = dx.hypot(dz);
                (distance <= DOCK_BEARING_RANGE).then(|| SpaceDockBearing {
                    name_key: d.name_key,
                    rel_rad: wrap_pi(dx.atan2(-dz) - yaw),
                    distance,
                    powered: d.powered,
                })
            })
            .collect();
        out.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        out.truncate(4);
        out
    }

    #[cfg(feature = "factory")]
    fn nearby_launch_chip(&self, target_dock_key: Option<&'static str>) -> Option<LaunchHudChip> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        let (phase_key, countdown_sec, fuel_ratio, held) =
            factory.nearest_launch_hud(self.player.body.pos.to_array(), LAUNCH_HUD_RANGE)?;
        Some(LaunchHudChip {
            phase_key,
            countdown_sec,
            fuel_ratio,
            held,
            target_dock_key,
        })
    }

    #[cfg(not(feature = "factory"))]
    fn nearby_launch_chip(&self, _target_dock_key: Option<&'static str>) -> Option<LaunchHudChip> {
        None
    }
}
