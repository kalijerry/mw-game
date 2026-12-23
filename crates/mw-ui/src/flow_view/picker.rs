//! 工艺树节点原地配方切换浮层与 `PreferredRecipe` 保存触发。

use mw_items::flow::FlowBook;
use mw_items::{ItemRegistry, PreferredRecipe};

use super::card::res_name;
use super::HEADER;
use crate::draw::{Align, DrawList, Rect};
use crate::recipe_window::station_name;
use crate::theme::{
    ACCENT, GOOD, PANEL, PANEL_EDGE, PANEL_LIGHT, SLOT, SLOT_HOVER, TEXT, TEXT_DIM, TEXT_SIZE,
};

const PICKER_W: f32 = 276.0;
const ROW_H: f32 = 26.0;
const TITLE_H: f32 = 26.0;
const PAD: f32 = 8.0;

/// 打开着的节点原地配方切换浮层状态。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RecipePicker {
    pub res: usize,
    pub item_key: String,
    pub anchor: (f32, f32),
    pub current: Option<usize>,
}

/// 浮层点击解析结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PickerChoice {
    /// 选中了第 `way_idx` 种做法，并附带其稳定配方标识（若存在）。
    Way {
        way_idx: usize,
        recipe_id: Option<String>,
    },
    /// 切换为直接备料（不展开配方）。
    Raw,
    /// 点在浮层外，关闭浮层。
    Dismiss,
}

impl RecipePicker {
    /// 计算浮层在屏幕内的完整矩形（自动钳制在顶栏之下与屏幕边界内）。
    pub(super) fn rect(&self, book: &FlowBook, screen: (f32, f32)) -> Rect {
        let rows = book.ways(self.res).len() + 1;
        let h = TITLE_H + PAD + rows as f32 * (ROW_H + 4.0) + PAD;
        let x = self
            .anchor
            .0
            .clamp(8.0, (screen.0 - PICKER_W - 8.0).max(8.0));
        let y = self
            .anchor
            .1
            .clamp(HEADER + 6.0, (screen.1 - h - 8.0).max(HEADER + 6.0));
        Rect::new(x, y, PICKER_W, h)
    }

    fn row_rect(panel: Rect, row: usize) -> Rect {
        Rect::new(
            panel.x + PAD,
            panel.y + TITLE_H + 4.0 + row as f32 * (ROW_H + 4.0),
            panel.w - PAD * 2.0,
            ROW_H,
        )
    }

    /// 命中检测：点中某一行返回对应切换指令，点中外部返回 [`PickerChoice::Dismiss`]。
    pub(super) fn hit(
        &self,
        book: &FlowBook,
        screen: (f32, f32),
        px: f32,
        py: f32,
    ) -> PickerChoice {
        let panel = self.rect(book, screen);
        if !panel.contains(px, py) {
            return PickerChoice::Dismiss;
        }
        let ways = book.ways(self.res);
        for (idx, way) in ways.iter().enumerate() {
            if Self::row_rect(panel, idx).contains(px, py) {
                return PickerChoice::Way {
                    way_idx: idx,
                    recipe_id: way.recipe_id.clone(),
                };
            }
        }
        if Self::row_rect(panel, ways.len()).contains(px, py) {
            return PickerChoice::Raw;
        }
        PickerChoice::Dismiss
    }

    pub(super) fn apply(
        self,
        book: &FlowBook,
        screen: (f32, f32),
        pointer: (f32, f32),
        choices: &mut std::collections::HashMap<usize, Option<usize>>,
        preferred: &mut PreferredRecipe,
        dirty: &mut bool,
    ) -> crate::ui_audio::UiSound {
        match self.hit(book, screen, pointer.0, pointer.1) {
            PickerChoice::Way { way_idx, recipe_id } => {
                choices.insert(self.res, Some(way_idx));
                if let Some(rid) = recipe_id {
                    preferred.insert(self.item_key, rid);
                    *dirty = true;
                }
                crate::ui_audio::UiSound::Tab
            }
            PickerChoice::Raw => {
                choices.insert(self.res, None);
                if preferred.remove(&self.item_key).is_some() {
                    *dirty = true;
                }
                crate::ui_audio::UiSound::Tab
            }
            PickerChoice::Dismiss => crate::ui_audio::UiSound::Back,
        }
    }

    /// 绘制原地配方切换浮层（复用 `theme.rs` 色板，自动适配 `Look`）。
    pub(super) fn draw(
        &self,
        book: &FlowBook,
        reg: &ItemRegistry,
        preferred: &PreferredRecipe,
        screen: (f32, f32),
        pointer: (f32, f32),
        out: &mut DrawList,
    ) {
        let panel = self.rect(book, screen);
        out.fill(panel, PANEL);
        out.frame(panel, ACCENT, 2.0);
        let name = res_name(reg, book.res(self.res));
        let title = crate::i18n::tr_args("ui.flow.picker.title", &[("name", &name)]);
        out.text(
            panel.x + PAD,
            panel.y + 6.0,
            title,
            TEXT_SIZE,
            ACCENT,
            Align::Left,
        );
        let pref_id = preferred.get(&self.item_key).map(String::as_str);
        let ways = book.ways(self.res);
        for (idx, way) in ways.iter().enumerate() {
            let r = Self::row_rect(panel, idx);
            let hover = r.contains(pointer.0, pointer.1);
            let selected = self.current == Some(idx);
            let is_pref = pref_id.is_some() && pref_id == way.recipe_id.as_deref();
            draw_row_bg(out, r, hover, selected);
            let station = station_name(reg, &way.station);
            let inputs = way
                .inputs
                .iter()
                .take(3)
                .map(|&(i, n)| format!("{}×{n}", res_name(reg, book.res(i))))
                .collect::<Vec<_>>()
                .join("+");
            let label = format!("{}. {} ({inputs} → ×{})", idx + 1, station, way.out);
            out.text(
                r.x + 6.0,
                r.y + 6.0,
                label,
                TEXT_SIZE - 1.0,
                TEXT,
                Align::Left,
            );
            if is_pref {
                let tag = crate::i18n::tr("ui.flow.picker.preferred");
                out.text(
                    r.right() - 6.0,
                    r.y + 6.0,
                    tag,
                    TEXT_SIZE - 2.0,
                    GOOD,
                    Align::Right,
                );
            }
        }
        let raw_r = Self::row_rect(panel, ways.len());
        let raw_hover = raw_r.contains(pointer.0, pointer.1);
        draw_row_bg(out, raw_r, raw_hover, self.current.is_none());
        let raw_label = crate::i18n::tr("ui.flow.picker.raw");
        out.text(
            raw_r.x + 6.0,
            raw_r.y + 6.0,
            raw_label,
            TEXT_SIZE - 1.0,
            TEXT_DIM,
            Align::Left,
        );
    }
}

fn draw_row_bg(out: &mut DrawList, r: Rect, hover: bool, selected: bool) {
    let bg = if selected {
        PANEL_LIGHT
    } else if hover {
        SLOT_HOVER
    } else {
        SLOT
    };
    out.fill(r, bg);
    out.frame(
        r,
        if selected { ACCENT } else { PANEL_EDGE },
        if selected { 1.5 } else { 1.0 },
    );
}
