//! 高阶电路路线分岔元数据：硅晶体、光学、生物培育三类路线的特征与环境需求对比。

/// 高阶电路工艺路线类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CircuitRouteKind {
    /// 硅晶体路线：工艺成熟、环境门槛适中，是进入信息时代的主干。
    SiliconCrystal,
    /// 光学路线：高带宽低发热，依赖精准光路与隔振地基。
    Optical,
    /// 生物培育路线：高算力与高并发调度，依赖供养回路与高洁净度。
    BioCultured,
}

/// 单条高阶电路路线的静态特征与对比元数据。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CircuitRouteMeta {
    /// 路线标识。
    pub kind: CircuitRouteKind,
    /// 路线中文名称。
    pub name: &'static str,
    /// 简短特征描述。
    pub summary: &'static str,
    /// 最低洁净度要求（0..=100）。
    pub min_cleanliness_pct: u8,
    /// 是否要求连续稳定供电。
    pub needs_power_stable: bool,
    /// 是否要求隔振地基保护。
    pub needs_vibration_isolation: bool,
    /// 是否要求营养液/废液供养回路。
    pub needs_nutrient_loop: bool,
    /// 相对产出效率百分比（以硅晶体路线为基准 100）。
    pub relative_yield_pct: u16,
    /// 相对耗电百分比（以硅晶体路线为基准 100）。
    pub relative_power_pct: u16,
    /// 布局复杂度星级（1..=5）。
    pub complexity_stars: u8,
    /// 环境搭建关键提示。
    pub env_notes: &'static str,
}

/// 三类高阶电路路线的完整对比表。
pub const CIRCUIT_ROUTES: [CircuitRouteMeta; 3] = [
    CircuitRouteMeta {
        kind: CircuitRouteKind::SiliconCrystal,
        name: "硅晶体电路",
        summary: "结构稳健、易于扩产，适合作为早期规模化晶圆主线。",
        min_cleanliness_pct: 80,
        needs_power_stable: true,
        needs_vibration_isolation: false,
        needs_nutrient_loop: false,
        relative_yield_pct: 100,
        relative_power_pct: 100,
        complexity_stars: 2,
        env_notes: "保持围合密封、基础滤网与持续供电即可稳定运行。",
    },
    CircuitRouteMeta {
        kind: CircuitRouteKind::Optical,
        name: "光学电路",
        summary: "高传输效率与低损耗，但对光束对齐和地基振动极为敏感。",
        min_cleanliness_pct: 90,
        needs_power_stable: true,
        needs_vibration_isolation: true,
        needs_nutrient_loop: false,
        relative_yield_pct: 160,
        relative_power_pct: 135,
        complexity_stars: 4,
        env_notes: "需在激光器、镜组与工位下方铺设隔振地基并远离振源。",
    },
    CircuitRouteMeta {
        kind: CircuitRouteKind::BioCultured,
        name: "生物培育电路",
        summary: "算力密度与调度并发最高，需维护营养液与废液供养回路。",
        min_cleanliness_pct: 95,
        needs_power_stable: true,
        needs_vibration_isolation: false,
        needs_nutrient_loop: true,
        relative_yield_pct: 220,
        relative_power_pct: 90,
        complexity_stars: 5,
        env_notes: "单条供养回路内任一机架停摆会牵连整条回路，需预留缓冲。",
    },
];

/// 按路线类别查询元数据。
pub const fn route_meta(kind: CircuitRouteKind) -> &'static CircuitRouteMeta {
    match kind {
        CircuitRouteKind::SiliconCrystal => &CIRCUIT_ROUTES[0],
        CircuitRouteKind::Optical => &CIRCUIT_ROUTES[1],
        CircuitRouteKind::BioCultured => &CIRCUIT_ROUTES[2],
    }
}

/// 返回全部三类高阶电路路线的只读对比表。
pub const fn route_comparison_table() -> &'static [CircuitRouteMeta] {
    &CIRCUIT_ROUTES
}

/// 根据当前洁净度与供电稳定性，筛出当前环境已可胜任的路线列表。
pub fn recommend_routes(cleanliness_pct: u8, power_stable: bool) -> Vec<CircuitRouteKind> {
    CIRCUIT_ROUTES
        .iter()
        .filter(|meta| {
            cleanliness_pct >= meta.min_cleanliness_pct
                && (!meta.needs_power_stable || power_stable)
        })
        .map(|meta| meta.kind)
        .collect()
}
