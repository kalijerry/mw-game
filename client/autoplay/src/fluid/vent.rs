//! 没人收的副产气接火炬：一种气装满了整台机器就停，线上要的那种也跟着断。
//!
//! 只看接管图和要跑的次数，决定哪台机器的哪个输出罐要接；摆法见 [`super::layout`]。

use super::chain::Side;
use super::{Plan, Stage};

/// 烧气的设备，也是它的工位名。
pub(super) const FLARE: &str = "flare_t3";
/// 副产气估计攒到这么多毫升才接：输出罐装得下 2000，少了自己存着就行。
const HOLDS: u32 = 2000;

/// 按主线和各支线要跑的次数给每一级定要不要接火炬。出成品的那台只跑几次，不接。
pub(super) fn open(plan: &mut Plan, main: &[u32], side: &[u32]) {
    let last = plan.main.len().saturating_sub(1);
    let mut side = side.iter();
    for branch in &mut plan.sides {
        if let Some(child) = &mut branch.nested {
            open_side(child, &mut side);
        }
        open_side(branch, &mut side);
    }
    for (stage, &runs) in plan.main.iter_mut().zip(main).take(last) {
        stage.vent = surplus(stage, 1, runs);
    }
}

fn open_side<'a>(branch: &mut Side, runs: &mut impl Iterator<Item = &'a u32>) {
    let end = branch.stages.len() - 1;
    for (i, (stage, &runs)) in branch.stages.iter_mut().zip(runs).enumerate() {
        let used = if i == end { branch.outlet } else { stage.feed };
        stage.vent = surplus(stage, used, runs);
    }
}

/// 线上取走第 `used` 个罐时，哪个别的罐会装不下。
fn surplus(stage: &Stage, used: u8, runs: u32) -> Option<u8> {
    let other = stage.gases.iter().filter(|g| g.0 != used);
    let full = other.filter(|g| g.1.saturating_mul(runs) >= HOLDS);
    full.map(|g| g.0).next()
}
