//! 载具五大物理中心（CoM / CoL / CoT / CoB / CoD）与力臂力矩统一结算。
//!
//! 坐标系遵循决策 0013 右手约定：前方 `-Z`、右方 `+X`、上方 `+Y`。
//! - 所有外力均经 [`torque_about`]（`τ = (r - r_CoM) × F`）对实时质心累加力矩；
//! - `+X` 力矩为抬头，`+Y` 力矩为左偏航，`+Z` 力矩为左滚转；
//! - 静止/建造态下 `CoL` 与 `CoT` 回退为翼面与推进器的几何加权位置，不依赖运动速度。
use rapier3d::prelude::Vector;

/// 单个物理中心在载具局部坐标系下的位置、合力与权重。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ForceCenter {
    /// 载具局部坐标位置（格）。
    pub pos: [f32; 3],
    /// 合力矢量（载具局部坐标，无量纲项目力单位）。
    pub force: [f32; 3],
    /// 权重标量（运行态为各贡献力大小之和；静止回退态为几何单元数），始终 `>= 0`。
    pub weight: f32,
}

impl ForceCenter {
    /// 从质心位置与质量构造质心节点。
    #[must_use]
    pub const fn mass_center(pos: [f32; 3], mass: f32) -> Self {
        Self {
            pos,
            force: [0.0; 3],
            weight: mass,
        }
    }
}

/// 载具五大物理中心（均位于载具局部坐标系，前 `-Z`、上 `+Y`、右 `+X`）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PhysicalCenters {
    /// 质心（含动态载货与进水质量），`weight` 为总质量。
    pub com: ForceCenter,
    /// 升力/气动中心；静止态回退为几何翼面加权中心。
    pub col: ForceCenter,
    /// 推力中心；静止态回退为推进器几何加权中心。
    pub cot: ForceCenter,
    /// 浮心（由真实排水固体 + 未进水空腔体积加权）；未入水时权重为零或取气囊中心。
    pub cob: ForceCenter,
    /// 阻力中心（气动阻力与水动阻力合力加权中心）。
    pub cod: ForceCenter,
}

/// 单个局部作用力样本，用于统一验证力臂力矩 `τ = (r - r_CoM) × F`。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ForceSample {
    /// 作用点（载具局部坐标，格）。
    pub at: [f32; 3],
    /// 力矢量（载具局部坐标）。
    pub force: [f32; 3],
}

/// 载具综合遥测快照，供仪表盘、三维中心叠加层与联机同步共用。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleTelemetry {
    /// 指示空速（IAS，格/秒；按海平面参考空气密度折算）。
    pub ias: f32,
    /// 真空速（TAS，格/秒；相对静止空气）。
    pub tas: f32,
    /// 迎角（度，俯仰平面内相对来流与机头 `-Z` 的夹角）。
    pub aoa_deg: f32,
    /// 采样位置空气密度（项目质量单位/格³）。
    pub rho_air: f32,
    /// 采样位置水密度（项目质量单位/格³）。
    pub rho_water: f32,
    /// 质心海拔高度（格，世界 `+Y`）。
    pub altitude: f32,
    /// 纵向静稳定裕度 `z_CoL - z_CoM`（格；前 `-Z` 约定下正值表示升力中心在质心后方）。
    pub static_margin: f32,
    /// 实时吃水深度（格）。
    pub draft: f32,
    /// 实时干舷高度（格；负值表示没顶）。
    pub freeboard: f32,
    /// 总排水体积（格³）。
    pub displacement: f32,
    /// 按容积加权的舱室进水比例（`0.0..=1.0`）。
    pub flood_pct: f32,
    /// 当前进水总质量（项目质量单位）。
    pub flood_mass: f32,
    /// 横向初稳心高 `GM_T`（格）。
    pub gm_transverse: f32,
    /// 纵向初稳心高 `GM_L`（格）。
    pub gm_longitudinal: f32,
    /// 失速预警（有翼面接近或进入失速区）。
    pub stall_warn: bool,
    /// 倾覆预警（负稳性 `GM_T < 0`、干舷没顶或大倾角横滚）。
    pub capsize_warn: bool,
    /// 总升力大小（项目力单位）。
    pub total_lift: f32,
    /// 总阻力大小（项目力单位）。
    pub total_drag: f32,
    /// 总推力大小（项目力单位）。
    pub total_thrust: f32,
    /// 总浮力大小（项目力单位）。
    pub total_buoyancy: f32,
    /// 载具当前总重力（项目力单位，`mass * g`）。
    pub weight: f32,
    /// 升力合力矢量（载具局部坐标）。
    pub lift_vec: [f32; 3],
    /// 阻力合力矢量（载具局部坐标）。
    pub drag_vec: [f32; 3],
    /// 推力合力矢量（载具局部坐标）。
    pub thrust_vec: [f32; 3],
    /// 浮力合力矢量（载具局部坐标）。
    pub buoyancy_vec: [f32; 3],
}

/// 计算单个作用力相对质心的右手叉乘力矩 `τ = (r - r_CoM) × F`。
#[must_use]
pub fn torque_about(com: [f32; 3], at: [f32; 3], force: [f32; 3]) -> [f32; 3] {
    let r = [at[0] - com[0], at[1] - com[1], at[2] - com[2]];
    [
        r[1] * force[2] - r[2] * force[1],
        r[2] * force[0] - r[0] * force[2],
        r[0] * force[1] - r[1] * force[0],
    ]
}

/// 严格按 `τ = sum((r_i - r_CoM) × F_i)` 汇总一组局部作用力的合力与合力矩。
#[must_use]
pub fn sum_forces_and_torques(com: [f32; 3], samples: &[ForceSample]) -> ([f32; 3], [f32; 3]) {
    let mut f_sum = [0.0f32; 3];
    let mut t_sum = [0.0f32; 3];
    for s in samples {
        let tau = torque_about(com, s.at, s.force);
        for i in 0..3 {
            f_sum[i] += s.force[i];
            t_sum[i] += tau[i];
        }
    }
    (f_sum, t_sum)
}

/// 单类别局部作用力的加权累加器。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct CenterAccum {
    pos_sum: Vector,
    force_sum: Vector,
    weight_sum: f32,
}

impl CenterAccum {
    pub fn record(&mut self, local_at: Vector, local_force: Vector) {
        let mag = local_force.length();
        if !mag.is_finite() || mag <= 1e-6 {
            return;
        }
        self.pos_sum += local_at * mag;
        self.force_sum += local_force;
        self.weight_sum += mag;
    }

    pub fn resolve(self, fallback: ForceCenter) -> ForceCenter {
        if self.weight_sum > 1e-6 {
            ForceCenter {
                pos: (self.pos_sum / self.weight_sum).into(),
                force: self.force_sum.into(),
                weight: self.weight_sum,
            }
        } else {
            fallback
        }
    }
}

/// 单步物理推进中记录的分类作用力账本（局部坐标）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ForceLedger {
    pub lift: CenterAccum,
    pub drag: CenterAccum,
    pub thrust: CenterAccum,
    pub buoyancy: CenterAccum,
    pub max_stall: f32,
}
