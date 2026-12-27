//! 控制柜吃进和吐出的物品。

/// 装在控制柜里、不消耗的东西：配好对的芯片、配不上对的芯片、普通控制线、复用控制线、氦三。
pub const INSTALLED: [&str; 5] = [
    "qubit_pair",
    "qubit_odd",
    "control_harness",
    "control_harness_mux",
    "helium3_charge",
];
/// 题带，一道题用一盘。
pub const TAPE: &str = "problem_tape";
/// 配比题的成果。
pub const RATIO_CARD: &str = "ratio_card";
/// 一道配比题出几张卡。
pub const CARDS_PER_JOB: u32 = 4;

/// 解析好的宿主编号。
#[derive(Clone, Copy, Debug)]
pub struct QuantumIds {
    pub(crate) installed: [u32; 5],
    pub(crate) tape: u32,
    pub(crate) card: u32,
}

impl QuantumIds {
    /// 把稳定键名换成宿主编号；缺一样就都不开工。
    pub fn resolve(item: impl Fn(&str) -> Option<u32>) -> Option<Self> {
        let mut installed = [0; 5];
        for (id, key) in installed.iter_mut().zip(INSTALLED) {
            *id = item(key)?;
        }
        Some(Self {
            installed,
            tape: item(TAPE)?,
            card: item(RATIO_CARD)?,
        })
    }
}
