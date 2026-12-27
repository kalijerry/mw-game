//! 引力压机三级的约束环、配料与产物，和它们的宿主编号。

use mw_endgame::gravity::Grade;

/// 每一级的约束环，与 [`Grade::ALL`] 同序。
pub const GRAVITY_RINGS: [&str; 3] = [
    "confinement_ring",
    "confinement_ring_t2",
    "confinement_ring_t3",
];
/// 每一级的配料与产物，与 [`Grade::ALL`] 同序；数量暂定。
pub const GRAVITY_CHARGES: [GravityCharge; 3] = [
    (&[("compressed_ash", 4)], "degenerate_matter"),
    (
        &[("degenerate_matter", 2), ("stellar_particle", 1)],
        "degenerate_matter_t2",
    ),
    (
        &[("degenerate_matter_t2", 2), ("star_core_fuel", 4)],
        "degenerate_matter_t3",
    ),
];
/// `(配料, 产物)`，一批出一份。
pub type GravityCharge = (&'static [(&'static str, u32)], &'static str);

pub(crate) struct Resolved {
    pub ring: u32,
    pub inputs: Vec<(u32, u32)>,
    pub output: u32,
}

/// 压机用到的宿主物品编号；缺任何一样的等级不开工。
#[derive(Default)]
pub struct GravityIds([Option<Resolved>; 3]);

impl GravityIds {
    /// 把稳定键名解析为宿主物品编号。
    pub fn resolve(item: impl Fn(&str) -> Option<u32>) -> Self {
        Self(std::array::from_fn(|i| {
            let (inputs, output) = GRAVITY_CHARGES[i];
            let inputs: Option<Vec<_>> = inputs.iter().map(|&(k, n)| Some((item(k)?, n))).collect();
            Some(Resolved {
                ring: item(GRAVITY_RINGS[i])?,
                inputs: inputs?,
                output: item(output)?,
            })
        }))
    }

    pub(crate) fn get(&self, grade: Grade) -> Option<&Resolved> {
        self.0[grade as usize].as_ref()
    }
}
