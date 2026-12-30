//! 机器的配方按钮和配方列表：按钮显示当前选择，点开后支持搜索过滤与输入→输出图标流对齐。
//!
//! 界面只管显示与点击，不知道配方从哪来：设备在 [`crate::machine::MachineModel::recipes`] 里给出选项，
//! 点击后界面调用 [`crate::machine::MachineModel::choose_recipe`]，由设备去落实。

mod match_card;
mod picker;

pub(crate) use match_card::match_card;
pub(crate) use picker::{clear_rect, draw_picker, row_at, scroll, search_rect};

use mw_items::ItemId;

use crate::console_frame::draw_console_button;
use crate::draw::{DrawList, IconKind, Rect};
use crate::widgets::{tooltip_lines, ButtonVariant};

/// 一个可选配方。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeOption {
    /// 配方编号，原样交回 `choose_recipe`。
    pub id: u32,
    /// 按钮上的短名，通常是主产物的名字。
    pub label: String,
    /// 悬停时的完整说明，例如“铁锭 ×2 → 齿轮 ×1”。
    pub tip: String,
    /// 一批的用料。
    pub inputs: Vec<(ItemId, u32)>,
    /// 一批的产物。
    pub outputs: Vec<(ItemId, u32)>,
    /// 一批进出的流体：(流体键, 毫升)。
    pub fluid_inputs: Vec<(String, u32)>,
    pub fluid_outputs: Vec<(String, u32)>,
}

/// 窗口的配方选项与当前选择。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipePick {
    /// 机器能做的全部配方，按配方表顺序。
    pub options: Vec<RecipeOption>,
    /// 当前指定的配方，`None` 为按库存自动选。
    pub current: Option<u32>,
    /// 要先选配方才开工：列表里没有“自动”这一项。
    pub must_pick: bool,
}

impl RecipePick {
    fn current_option(&self) -> Option<&RecipeOption> {
        self.current
            .and_then(|id| self.options.iter().find(|o| o.id == id))
    }
}

/// 按钮在机器区里的位置，`origin` 是机器区左上角。
pub(crate) fn button_rect(origin: (f32, f32)) -> Rect {
    Rect::new(origin.0 + 136.0, origin.1 + 58.0, 92.0, 22.0)
}

/// 点击机器区里的按钮：是配方按钮就返回 `true`（打开列表），阀门按钮直接处理。
pub(crate) fn click(
    machine: &mut dyn crate::machine::MachineModel,
    origin: (f32, f32),
    pointer: (f32, f32),
    back: bool,
    picker: &mut Option<usize>,
    query: &mut String,
) -> bool {
    if machine.recipes().is_none() {
        return crate::machine_valve::click(machine, origin, pointer, back);
    }
    let hit = button_rect(origin).contains(pointer.0, pointer.1);
    if hit {
        *picker = Some(0);
        query.clear();
    }
    hit
}

/// 画配方按钮或阀门按钮（同一个位置，一台机器只有其一）。
pub(crate) fn draw_controls(
    out: &mut DrawList,
    origin: (f32, f32),
    machine: &dyn crate::machine::MachineModel,
    pointer: (f32, f32),
    screen: (f32, f32),
) {
    if let Some(pick) = machine.recipes() {
        draw(out, origin, &pick, pointer, screen);
    } else if let Some(valve) = machine.valve() {
        crate::machine_valve::draw(out, origin, valve, pointer, screen);
    }
}

/// 画按钮；指针在上面时给出悬停说明。
fn draw(
    out: &mut DrawList,
    origin: (f32, f32),
    pick: &RecipePick,
    pointer: (f32, f32),
    screen: (f32, f32),
) {
    let rect = button_rect(origin);
    let hover = rect.contains(pointer.0, pointer.1);
    let cur = pick.current_option();
    let (auto, auto_tip) = match pick.must_pick {
        true => ("ui.machine.recipe_pick", "ui.machine.recipe_pick_tip"),
        false => ("ui.machine.recipe_auto", "ui.machine.recipe_auto_tip"),
    };
    let label = cur.map_or_else(|| crate::i18n::tr(auto), |o| o.label.clone());
    draw_console_button(
        out,
        rect,
        &label,
        match (cur.is_some(), pick.must_pick) {
            (true, _) => ButtonVariant::Secondary,
            (false, true) => ButtonVariant::Primary,
            (false, false) => ButtonVariant::Ghost,
        },
        Some(IconKind::Process),
        hover,
        true,
    );
    if hover {
        let hint = crate::i18n::tr("ui.machine.recipe_hint");
        let tip = cur.map_or_else(|| crate::i18n::tr(auto_tip), |o| o.tip.clone());
        tooltip_lines(out, &[&hint, &tip], pointer.0, pointer.1, screen);
    }
}
