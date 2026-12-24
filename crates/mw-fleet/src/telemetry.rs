//! 五大物理中心查询与紧凑联机遥测快照（单车含可选标记 64 字节，飞机多 2 字节）。
use crate::fleet::{Fleet, State};
use mw_physics::DEFAULT_WATER_DENSITY;
use mw_space_store::SpaceKey;
use mw_vehicle::{ForceCenter, PhysicalCenters, Status, VehicleTelemetry};

/// 联机紧凑遥测快照，由服务端随 [`crate::VehicleView`] 下发给远端客户端。
///
/// 线上编码（含 `Option` 标记字节）64 字节：`1 + 1 + 12×2 + 15×2 + 4×2 = 64`；
/// 有机翼、算得出起飞速度的再加 2 字节，带气囊的再加 4 字节。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TelemetryView {
    /// 总质量（量化精度 `0.1`）。
    pub mass: f32,
    /// 指示空速（IAS，格/秒，量化精度 `0.01`）。
    pub ias: f32,
    /// 真空速（TAS，格/秒，量化精度 `0.01`）。
    pub tas: f32,
    /// 迎角（度，量化精度 `0.01`）。
    pub aoa_deg: f32,
    /// 当地空气密度（量化精度 `0.0001`）。
    pub rho_air: f32,
    /// 吃水深度（格，量化精度 `0.01`）。
    pub draft: f32,
    /// 干舷高度（格，量化精度 `0.01`）。
    pub freeboard: f32,
    /// 总排水体积（格³，量化精度 `0.1`）。
    pub displacement: f32,
    /// 舱室进水比例（`0.0..=1.0`，量化精度 `1/65535`）。
    pub flood_pct: f32,
    /// 进水总质量（量化精度 `0.1`）。
    pub flood_mass: f32,
    /// 横向初稳心高 `GM_T`（格，量化精度 `0.01`）。
    pub gm_transverse: f32,
    /// 纵向初稳心高 `GM_L`（格，量化精度 `0.01`）。
    pub gm_longitudinal: f32,
    /// 失速预警。
    pub stall_warn: bool,
    /// 倾覆预警。
    pub capsize_warn: bool,
    /// 是否休眠。
    pub asleep: bool,
    /// 质心（载具局部坐标，量化精度 `0.01`）。
    pub com: [f32; 3],
    /// 升力中心（载具局部坐标，量化精度 `0.01`）。
    pub col: [f32; 3],
    /// 推力中心（载具局部坐标，量化精度 `0.01`）。
    pub cot: [f32; 3],
    /// 浮心（载具局部坐标，量化精度 `0.01`）。
    pub cob: [f32; 3],
    /// 阻力中心（载具局部坐标，量化精度 `0.01`）。
    pub cod: [f32; 3],
    /// 总升力大小（量化精度 `0.5`）。
    pub total_lift: f32,
    /// 总阻力大小（量化精度 `0.5`）。
    pub total_drag: f32,
    /// 总推力大小（量化精度 `0.5`）。
    pub total_thrust: f32,
    /// 总浮力大小（量化精度 `0.5`）。
    pub total_buoyancy: f32,
    /// 离地要多快（格/秒，量化精度 `0.01`）；没有机翼时为 `None`。
    pub takeoff: Option<f32>,
    /// 气囊热度（`0.0..=1.0`，量化精度 `0.0001`）；不带气囊为 0。
    pub heat: f32,
    /// 浮力与重力之比（量化精度 `0.001`）；不带气囊为 0。
    pub buoyant: f32,
}

impl TelemetryView {
    /// 从权威 [`Status`] 生成紧凑遥测快照。
    #[must_use]
    pub fn from_status(s: &Status) -> Self {
        let t = &s.telemetry;
        let c = &s.centers;
        Self {
            mass: s.mass,
            ias: t.ias,
            tas: t.tas,
            aoa_deg: t.aoa_deg,
            rho_air: t.rho_air,
            draft: t.draft,
            freeboard: t.freeboard,
            displacement: t.displacement,
            flood_pct: t.flood_pct,
            flood_mass: t.flood_mass,
            gm_transverse: t.gm_transverse,
            gm_longitudinal: t.gm_longitudinal,
            stall_warn: t.stall_warn,
            capsize_warn: t.capsize_warn,
            asleep: s.asleep,
            com: c.com.pos,
            col: c.col.pos,
            cot: c.cot.pos,
            cob: c.cob.pos,
            cod: c.cod.pos,
            total_lift: t.total_lift,
            total_drag: t.total_drag,
            total_thrust: t.total_thrust,
            total_buoyancy: t.total_buoyancy,
            takeoff: s.takeoff,
            heat: s.heat,
            buoyant: s.buoyant,
        }
    }

    /// 还原为客户端可直接读取的 [`Status`]（不运行本地物理）。
    #[must_use]
    pub fn to_status(&self, altitude: f32) -> Status {
        let centers = PhysicalCenters {
            com: ForceCenter::mass_center(self.com, self.mass),
            col: ForceCenter {
                pos: self.col,
                force: [0.0; 3],
                weight: self.total_lift,
            },
            cot: ForceCenter {
                pos: self.cot,
                force: [0.0; 3],
                weight: self.total_thrust,
            },
            cob: ForceCenter {
                pos: self.cob,
                force: [0.0; 3],
                weight: self.total_buoyancy.max(self.displacement),
            },
            cod: ForceCenter {
                pos: self.cod,
                force: [0.0; 3],
                weight: self.total_drag,
            },
        };
        let telemetry = VehicleTelemetry {
            ias: self.ias,
            tas: self.tas,
            aoa_deg: self.aoa_deg,
            rho_air: self.rho_air,
            rho_water: DEFAULT_WATER_DENSITY as f32,
            altitude,
            static_margin: self.col[2] - self.com[2],
            draft: self.draft,
            freeboard: self.freeboard,
            displacement: self.displacement,
            flood_pct: self.flood_pct,
            flood_mass: self.flood_mass,
            gm_transverse: self.gm_transverse,
            gm_longitudinal: self.gm_longitudinal,
            stall_warn: self.stall_warn,
            capsize_warn: self.capsize_warn,
            total_lift: self.total_lift,
            total_drag: self.total_drag,
            total_thrust: self.total_thrust,
            total_buoyancy: self.total_buoyancy,
            weight: 0.0,
            lift_vec: [0.0; 3],
            drag_vec: [0.0; 3],
            thrust_vec: [0.0; 3],
            buoyancy_vec: [0.0; 3],
        };
        Status {
            mass: self.mass,
            center: self.com,
            heat: self.heat,
            buoyant: self.buoyant,
            flood: self.flood_pct,
            takeoff: self.takeoff,
            asleep: self.asleep,
            centers,
            telemetry,
        }
    }
}

impl Fleet {
    /// 注入维度标识并透传给所有物理区域，供多维度 `MediumField` / `GravityField` 查表。
    pub fn set_dimension(&mut self, dim: mw_physics::DimensionId) {
        self.physics.set_dimension(dim);
    }

    /// 注入统一介质场并透传给所有现有及后续新增的物理区域。
    pub fn set_medium_field<F>(&mut self, field: F)
    where
        F: mw_physics::MediumField + Send + Sync + 'static,
    {
        self.physics.set_medium_field(field);
    }

    /// 注入分层大气廓线并透传给所有现有及后续新增的物理区域。
    pub fn set_atmosphere(&mut self, profile: mw_physics::AtmosphereProfile) {
        self.physics.set_medium_field(profile);
    }

    /// 清除显式介质场，回退到均匀常量 `tune.air` 与 `tune.water`。
    pub fn clear_medium_field(&mut self) {
        self.physics.clear_medium_field();
    }

    /// 查询指定世界位置与时刻的统一介质样本。
    #[must_use]
    pub fn medium_sample(&self, at: [f64; 3], time_ms: u64) -> mw_physics::MediumSample {
        self.physics.medium_sample(at, time_ms)
    }

    /// 读取指定载具的五大物理中心（单机取实时物理，联机取服务端遥测）。
    #[must_use]
    pub fn centers(&self, key: SpaceKey) -> Option<PhysicalCenters> {
        self.status(key).map(|s| s.centers)
    }

    /// 读取指定载具的综合遥测快照（单机取实时物理，联机取服务端遥测）。
    #[must_use]
    pub fn telemetry(&self, key: SpaceKey) -> Option<VehicleTelemetry> {
        self.status(key).map(|s| s.telemetry)
    }

    /// 导出可随 [`crate::VehicleView`] 线上发送的紧凑遥测快照。
    #[must_use]
    pub fn telemetry_view(&self, key: SpaceKey) -> Option<TelemetryView> {
        match &self.berths.get(&key)?.state {
            State::Live(id) => self
                .physics
                .status(*id)
                .map(|s| TelemetryView::from_status(&s)),
            State::Mirrored(_, spin) => spin.telemetry,
            State::Frozen(..) => None,
        }
    }
}
