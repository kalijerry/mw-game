//! 盘卡操作里携带的编码摆放，只认物品登记键。

use crate::PatternDraft;
use mw_items::ItemRegistry;

/// 按物品登记键描述的编码摆放。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftNames {
    /// 加工模式。
    pub processing: bool,
    /// 九个输入格。
    pub inputs: [Option<(String, u32)>; 9],
    /// 加工模式的产物。
    pub outputs: [Option<(String, u32)>; 3],
    /// 加工模式下超过九格的额外物品输入。
    pub extra_inputs: Vec<(String, u32)>,
    /// 加工模式下超过三格的额外物品输出。
    pub extra_outputs: Vec<(String, u32)>,
    /// 加工模式的流体输入：（流体登记键，毫升）。
    pub fluid_inputs: Vec<(String, u32)>,
    /// 加工模式的流体输出：（流体登记键，毫升）。
    pub fluid_outputs: Vec<(String, u32)>,
}

impl DraftNames {
    /// 是否含有超过 9 格输入、超过 3 格输出或流体项。
    pub(super) fn is_extended(&self) -> bool {
        !self.extra_inputs.is_empty()
            || !self.extra_outputs.is_empty()
            || !self.fluid_inputs.is_empty()
            || !self.fluid_outputs.is_empty()
    }

    pub(super) fn resolve(&self, items: &ItemRegistry) -> Option<PatternDraft> {
        let cell = |c: &Option<(String, u32)>| match c {
            None => Some(None),
            Some((name, n)) => items.id(name).map(|id| Some((id.0, *n))),
        };
        let extra = |rows: &[(String, u32)]| -> Option<Vec<(u32, u32)>> {
            rows.iter()
                .map(|(name, n)| items.id(name).map(|id| (id.0, *n)))
                .collect()
        };
        let mut out = PatternDraft {
            processing: self.processing,
            extra_inputs: extra(&self.extra_inputs)?,
            extra_outputs: extra(&self.extra_outputs)?,
            fluid_inputs: self.fluid_inputs.clone(),
            fluid_outputs: self.fluid_outputs.clone(),
            ..PatternDraft::default()
        };
        for (to, from) in out.inputs.iter_mut().zip(&self.inputs) {
            *to = cell(from)?;
        }
        for (to, from) in out.outputs.iter_mut().zip(&self.outputs) {
            *to = cell(from)?;
        }
        Some(out)
    }
}
