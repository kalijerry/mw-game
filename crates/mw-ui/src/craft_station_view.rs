//! 锻造台、切石机与织布机的纯确定性交互视图状态模型（无渲染、墙钟与线程）。
use serde::{Deserialize, Serialize};

mod smithing;
pub use smithing::SmithingPreviewReject;

pub const MAX_LOOM_LAYERS: usize = 6;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CraftStationError {
    EmptySlot,
    IndexOutOfBounds { index: usize, len: usize },
    ZeroQuantity,
    MaxLayersReached { max: usize },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationSlotEntry {
    pub item_id: String,
    pub count: u32,
    pub label: String,
    pub durability_pct: Option<u8>,
    pub affix_count: u8,
}
impl StationSlotEntry {
    pub fn new(item_id: impl Into<String>, count: u32, label: impl Into<String>) -> Self {
        Self {
            item_id: item_id.into(),
            count,
            label: label.into(),
            durability_pct: None,
            affix_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmithingSlotKind {
    Template,
    Gear,
    Material,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmithingMode {
    #[default]
    Upgrade,
    Trim,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmithingPreview {
    pub mode: SmithingMode,
    pub ready: bool,
    pub missing_slots: Vec<SmithingSlotKind>,
    pub result_label: Option<String>,
    pub affix_count: u8,
    pub keeps_durability_pct: Option<u8>,
    pub keeps_custom_name: Option<String>,
}

/// 锻造台视图状态（模板 / 装备 / 材料三槽）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmithingStationState {
    mode: SmithingMode,
    slots: [Option<StationSlotEntry>; 3],
}

impl SmithingStationState {
    pub fn toggle_mode(&mut self) {
        self.mode = match self.mode {
            SmithingMode::Upgrade => SmithingMode::Trim,
            SmithingMode::Trim => SmithingMode::Upgrade,
        };
    }
    pub fn slot(&self, kind: SmithingSlotKind) -> Option<&StationSlotEntry> {
        self.slots[kind as usize].as_ref()
    }
    pub fn put(
        &mut self,
        kind: SmithingSlotKind,
        mut entry: StationSlotEntry,
    ) -> Result<Option<StationSlotEntry>, CraftStationError> {
        if entry.count == 0 {
            return Err(CraftStationError::ZeroQuantity);
        }
        entry.durability_pct = entry.durability_pct.map(|p| p.min(100));
        Ok(self.slots[kind as usize].replace(entry))
    }
    pub fn take(&mut self, kind: SmithingSlotKind) -> Result<StationSlotEntry, CraftStationError> {
        self.slots[kind as usize]
            .take()
            .ok_or(CraftStationError::EmptySlot)
    }
    pub fn clear(&mut self) {
        self.slots = [None, None, None];
    }
    /// 生成槽位展示摘要。
    /// 实际操作是否可用由 [Self::preview_with_rules] 判断。
    pub fn preview(&self) -> SmithingPreview {
        use SmithingSlotKind::{Gear, Material, Template};
        let missing_slots: Vec<_> = [Template, Gear, Material]
            .into_iter()
            .filter(|&k| self.slot(k).is_none())
            .collect();
        let ready = missing_slots.is_empty();
        let tag = match self.mode {
            SmithingMode::Upgrade => "upgrade",
            SmithingMode::Trim => "trim",
        };
        let mut p = SmithingPreview {
            mode: self.mode,
            ready,
            missing_slots,
            result_label: None,
            affix_count: 0,
            keeps_durability_pct: None,
            keeps_custom_name: None,
        };
        if let [Some(t), Some(g), Some(m)] = &self.slots {
            p.result_label = Some(format!("{} [{} + {}]", g.label, tag, m.label));
            p.affix_count = g.affix_count;
            p.keeps_durability_pct = g.durability_pct;
            p.keeps_custom_name =
                (!t.item_id.is_empty() && !g.label.is_empty()).then(|| g.label.clone());
        }
        p
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StonecutterOutput {
    pub output_id: String,
    pub label: String,
    pub yield_per_input: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StonecutterPreview {
    pub output_id: String,
    pub label: String,
    pub input_consumed: u32,
    pub total_output: u32,
}

/// 切石机快选视图状态。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StonecutterViewState {
    input: Option<StationSlotEntry>,
    outputs: Vec<StonecutterOutput>,
    filter: String,
    selected: Option<usize>,
    batch_count: u32,
}

impl StonecutterViewState {
    pub fn new(outputs: Vec<StonecutterOutput>) -> Self {
        Self {
            outputs,
            ..Self::default()
        }
    }
    pub fn set_input(&mut self, entry: Option<StationSlotEntry>) {
        self.input = entry.filter(|i| i.count > 0).map(|mut i| {
            i.durability_pct = i.durability_pct.map(|p| p.min(100));
            i
        });
        let avail = self.input.as_ref().map_or(0, |i| i.count);
        self.batch_count = if avail == 0 {
            0
        } else {
            self.batch_count.clamp(1, avail)
        };
    }
    pub fn set_filter(&mut self, query: impl Into<String>) {
        self.filter = query.into().trim().to_ascii_lowercase();
        let len = self.filtered_indices().len();
        self.selected = self.selected.filter(|&i| i < len);
    }
    pub fn filtered_indices(&self) -> Vec<usize> {
        let q = &self.filter;
        self.outputs
            .iter()
            .enumerate()
            .filter(|(_, o)| {
                q.is_empty()
                    || o.output_id.to_ascii_lowercase().contains(q)
                    || o.label.to_ascii_lowercase().contains(q)
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub fn select(&mut self, index: usize) -> Result<&StonecutterOutput, CraftStationError> {
        let list = self.filtered_indices();
        let &raw = list.get(index).ok_or(CraftStationError::IndexOutOfBounds {
            index,
            len: list.len(),
        })?;
        self.selected = Some(index);
        Ok(&self.outputs[raw])
    }
    pub fn set_batch_count(&mut self, count: u32) -> u32 {
        self.batch_count = count.min(self.input.as_ref().map_or(0, |i| i.count));
        self.batch_count
    }
    pub fn preview(&self) -> Option<StonecutterPreview> {
        let input = self.input.as_ref()?;
        let out = &self.outputs[*self.filtered_indices().get(self.selected?)?];
        let consumed = self.batch_count.min(input.count);
        (consumed > 0).then(|| StonecutterPreview {
            output_id: out.output_id.clone(),
            label: out.label.clone(),
            input_consumed: consumed,
            total_output: consumed.saturating_mul(out.yield_per_input),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoomLayer {
    pub pattern_id: String,
    pub dye_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoomPreview {
    pub base_color: Option<String>,
    pub layers: Vec<LoomLayer>,
    pub remaining_layers: usize,
    pub can_apply: bool,
}

/// 织布机视图状态（最多 6 层实时预览栈）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoomViewState {
    base_color: Option<String>,
    dye_id: Option<String>,
    patterns: Vec<String>,
    selected_pattern: Option<usize>,
    layers: Vec<LoomLayer>,
}

impl LoomViewState {
    pub fn new(patterns: Vec<String>) -> Self {
        Self {
            patterns,
            ..Self::default()
        }
    }
    pub fn set_base_color(&mut self, color: Option<String>) {
        self.base_color = color.filter(|s| !s.is_empty());
    }
    pub fn set_dye(&mut self, dye_id: Option<String>) {
        self.dye_id = dye_id.filter(|s| !s.is_empty());
    }
    pub fn select_pattern(&mut self, index: usize) -> Result<&str, CraftStationError> {
        let len = self.patterns.len();
        let name = self
            .patterns
            .get(index)
            .ok_or(CraftStationError::IndexOutOfBounds { index, len })?;
        self.selected_pattern = Some(index);
        Ok(name.as_str())
    }
    pub fn apply_selected_layer(&mut self) -> Result<usize, CraftStationError> {
        if self.layers.len() >= MAX_LOOM_LAYERS {
            return Err(CraftStationError::MaxLayersReached {
                max: MAX_LOOM_LAYERS,
            });
        }
        let dye_id = self.dye_id.clone().ok_or(CraftStationError::EmptySlot)?;
        let index = self.selected_pattern.ok_or(CraftStationError::EmptySlot)?;
        if self.base_color.is_none() {
            return Err(CraftStationError::EmptySlot);
        }
        let len = self.patterns.len();
        let pattern_id = self
            .patterns
            .get(index)
            .cloned()
            .ok_or(CraftStationError::IndexOutOfBounds { index, len })?;
        self.layers.push(LoomLayer { pattern_id, dye_id });
        Ok(self.layers.len())
    }
    pub fn pop_layer(&mut self) -> Result<LoomLayer, CraftStationError> {
        self.layers.pop().ok_or(CraftStationError::EmptySlot)
    }
    pub fn preview(&self) -> LoomPreview {
        let remaining_layers = MAX_LOOM_LAYERS.saturating_sub(self.layers.len());
        let ok = self.base_color.is_some()
            && self.dye_id.is_some()
            && self
                .selected_pattern
                .is_some_and(|i| i < self.patterns.len());
        LoomPreview {
            base_color: self.base_color.clone(),
            layers: self.layers.clone(),
            remaining_layers,
            can_apply: ok && remaining_layers > 0,
        }
    }
}
