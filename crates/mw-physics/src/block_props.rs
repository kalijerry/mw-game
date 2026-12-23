//! 方块材质族与单体物理属性定义（密度、外形体积分数、阻力系数、水密性）。
//!
//! 遵循决策 0013 第四节：以“一格标准水”的质量为 `1.0`（`ρ_water = 1.0`），
//! 将材料本征密度 `density` 与几何外形占空比 `volume_fraction` 解耦，
//! 单格有效质量默认取 `density * volume_fraction`（可由 `per_cell_mass_override` 覆盖）。
use crate::PhysicsError;

/// 方块物理材质族，对应决策 0013 第四节的参考密度表。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MaterialFamily {
    /// 空气或内部空腔。
    Air,
    /// 织物、帆布与气囊布。
    Cloth,
    /// 原木、木板等木材。
    Wood,
    /// 轻合金、航空蒙皮与复合材料。
    Composite,
    /// 玻璃与透明窗框。
    Glass,
    /// 石材、圆石、混凝土等。
    Stone,
    /// 钢铁等常用结构金属。
    Metal,
    /// 铜、黄铜等重金属。
    HeavyMetal,
    /// 铅块、压载配重。
    Ballast,
    /// 水等标准流体。
    Fluid,
}

impl MaterialFamily {
    /// 全部材质族列表（固定顺序，用于遍历与测试核对）。
    pub const ALL: [Self; 10] = [
        Self::Air,
        Self::Cloth,
        Self::Wood,
        Self::Composite,
        Self::Glass,
        Self::Stone,
        Self::Metal,
        Self::HeavyMetal,
        Self::Ballast,
        Self::Fluid,
    ];

    /// 返回材质族的参考本征密度（`u_m / 格³`，以水 `1.0` 为基准）。
    ///
    /// 其中 [`Self::Cloth`] 取 `0.40`，配合默认 `volume_fraction = 0.10`
    /// 折算单格质量 `0.04`（与决策 0013 §4.1 的 `0.08 × 0.50 = 0.04` 等价）。
    #[must_use]
    pub const fn default_density(self) -> f32 {
        match self {
            Self::Air => 0.0,
            Self::Cloth => 0.40,
            Self::Wood => 0.55,
            Self::Composite => 2.70,
            Self::Glass => 2.50,
            Self::Stone => 2.40,
            Self::Metal => 7.80,
            Self::HeavyMetal => 8.90,
            Self::Ballast => 11.30,
            Self::Fluid => 1.00,
        }
    }

    /// 返回材质族的默认几何外形体积分数（`0.0..=1.0`）。
    #[must_use]
    pub const fn default_volume_fraction(self) -> f32 {
        match self {
            Self::Air => 0.0,
            Self::Cloth => 0.10,
            Self::Wood
            | Self::Composite
            | Self::Glass
            | Self::Stone
            | Self::Metal
            | Self::HeavyMetal
            | Self::Ballast
            | Self::Fluid => 1.0,
        }
    }

    /// 返回材质族的默认寄生阻力系数 `C_D`。
    #[must_use]
    pub const fn default_drag_coeff(self) -> f32 {
        match self {
            Self::Air => 0.0,
            Self::Cloth => 1.20,
            Self::Fluid => 1.00,
            Self::Wood
            | Self::Composite
            | Self::Glass
            | Self::Stone
            | Self::Metal
            | Self::HeavyMetal
            | Self::Ballast => 1.05,
        }
    }

    /// 返回材质族默认是否水密（可围成排水或储气空腔）。
    #[must_use]
    pub const fn default_watertight(self) -> bool {
        !matches!(self, Self::Air | Self::Fluid)
    }
}

/// 单个方块的物理属性定义。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockPhysicsDef {
    /// 所属材质族。
    pub family: MaterialFamily,
    /// 材料本征密度（`u_m / 格³`，有限且非负）。
    pub density: f32,
    /// 几何外形体积分数（有限且位于 `[0.0, 1.0]`）。
    pub volume_fraction: f32,
    /// 外形阻力系数 `C_D`（有限且非负）。
    pub drag_coeff: f32,
    /// 是否水密（参与舱室与气囊封闭判定）。
    pub watertight: bool,
    /// 可选的单格固定质量覆盖（有限且非负）；为 `None` 时取 `density * volume_fraction`。
    pub per_cell_mass_override: Option<f32>,
}

impl BlockPhysicsDef {
    /// 按材质族生成默认方块物理属性。
    #[must_use]
    pub const fn for_family(family: MaterialFamily) -> Self {
        Self {
            family,
            density: family.default_density(),
            volume_fraction: family.default_volume_fraction(),
            drag_coeff: family.default_drag_coeff(),
            watertight: family.default_watertight(),
            per_cell_mass_override: None,
        }
    }

    /// 返回替换外形体积分数后的副本。
    #[must_use]
    pub const fn with_volume_fraction(mut self, volume_fraction: f32) -> Self {
        self.volume_fraction = volume_fraction;
        self
    }

    /// 返回替换水密性后的副本。
    #[must_use]
    pub const fn with_watertight(mut self, watertight: bool) -> Self {
        self.watertight = watertight;
        self
    }

    /// 返回替换阻力系数后的副本。
    #[must_use]
    pub const fn with_drag_coeff(mut self, drag_coeff: f32) -> Self {
        self.drag_coeff = drag_coeff;
        self
    }

    /// 计算该定义下的单格有效质量。
    #[must_use]
    pub fn effective_mass(self) -> f32 {
        self.per_cell_mass_override
            .unwrap_or(self.density * self.volume_fraction)
    }

    /// 校验全部数值字段是否有限且处于合法区间。
    ///
    /// # Errors
    ///
    /// 密度、阻力系数、覆盖质量非有限或为负，或 `volume_fraction` 超出 `[0.0, 1.0]` 时
    /// 返回 [`PhysicsError::InvalidValue`]。
    pub fn validate(&self) -> Result<(), PhysicsError> {
        if !self.density.is_finite() || self.density < 0.0 {
            return Err(PhysicsError::InvalidValue(
                "方块本征密度必须为有限非负数".into(),
            ));
        }
        if !self.volume_fraction.is_finite() || !(0.0..=1.0).contains(&self.volume_fraction) {
            return Err(PhysicsError::InvalidValue(
                "方块体积分数必须为 [0, 1] 内的有限数".into(),
            ));
        }
        if !self.drag_coeff.is_finite() || self.drag_coeff < 0.0 {
            return Err(PhysicsError::InvalidValue(
                "方块阻力系数必须为有限非负数".into(),
            ));
        }
        if let Some(m) = self.per_cell_mass_override {
            if !m.is_finite() || m < 0.0 {
                return Err(PhysicsError::InvalidValue(
                    "方块质量覆盖必须为有限非负数".into(),
                ));
            }
        }
        Ok(())
    }
}
