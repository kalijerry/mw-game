//! 汽轮机叶轮预设、效率曲线与过热参数定义。

/// 汽轮机叶轮规格参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rotor {
    /// 叶轮短标识。
    pub id: &'static str,
    /// 最佳进汽流量，单位毫升/秒。
    pub best_ml_s: u64,
    /// 最佳流量下的峰值效率，单位千分比。
    pub peak_permille: u64,
    /// 额定运行寿命，单位秒。
    pub life_s: u64,
}
/// 可拆换的 5 档标准叶轮预设，按规格升序排列。
pub const ROTORS: [Rotor; 5] = [
    Rotor {
        id: "iron",
        best_ml_s: 200,
        peak_permille: 700,
        life_s: 20 * 3600,
    },
    Rotor {
        id: "steel",
        best_ml_s: 400,
        peak_permille: 800,
        life_s: 40 * 3600,
    },
    Rotor {
        id: "titanium",
        best_ml_s: 800,
        peak_permille: 850,
        life_s: 80 * 3600,
    },
    Rotor {
        id: "refractory",
        best_ml_s: 1600,
        peak_permille: 900,
        life_s: 160 * 3600,
    },
    Rotor {
        id: "superalloy",
        best_ml_s: 3200,
        peak_permille: 920,
        life_s: 320 * 3600,
    },
];

/// 整机汽轮机组固定装着的叶轮，不是物品，不能拆换，也不磨损。
///
/// 最佳进汽 32,000 毫升/秒正好是一座满装池式堆芯的蒸汽量，出力 14,400 单位/秒，
/// 略低于两个六档能量口的 14,580。待平衡。
pub const GRAND_ROTOR: Rotor = Rotor {
    id: "grand",
    best_ml_s: 32_000,
    peak_permille: 900,
    life_s: u64::MAX / 1000,
};

/// 计算给定流量下的叶轮效率千分比；磨损状态（`worn`）下效率减半。
pub fn efficiency_permille(r: &Rotor, flow_ml_s: u64, worn: bool) -> u64 {
    let f = u128::from(r.best_ml_s);
    if f == 0 {
        return 0;
    }
    let delta = u128::from(r.best_ml_s.abs_diff(flow_ml_s));
    let peak = u128::from(r.peak_permille.min(1000));
    let scale = (2 * f).saturating_sub(delta);
    (peak * scale / if worn { 4 * f } else { 2 * f }) as u64
}

/// 预留的过热蒸汽参数定义（暂未参与当前出力计算）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuperheatSpec {
    /// 过热加成千分比。
    pub boost_permille: u64,
    /// 每毫升蒸汽附加的过热热量。
    pub extra_heat_per_ml: u64,
}
