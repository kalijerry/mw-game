//! 整厂工序的完整账目。

use super::PLANTS;
use crate::Work;

pub(crate) fn plant_work() -> impl Iterator<Item = Work> {
    let steps = PLANTS
        .iter()
        .flat_map(|p| p.all_steps().map(move |s| (p.terminal, s)));
    steps.map(|(terminal, s)| Work {
        block: s.block,
        terminal,
        inputs: s.inputs.to_vec(),
        fluids_in: s.fluids_in.to_vec(),
        outputs: s.outputs.to_vec(),
        fluids_out: s.fluids_out.to_vec(),
        ms: s.ms,
        power: s.power,
    })
}
