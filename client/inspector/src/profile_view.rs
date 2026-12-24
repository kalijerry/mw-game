//! 采样页：左上热点函数表，右上选中函数的汇编，下面火焰图。

use crate::profile::Sampled;
use crate::theme;
use egui::{pos2, vec2, Align2, CentralPanel, FontId, Grid, Panel, Rect, RichText};
use egui::{ScrollArea, Sense, Ui};
use mw_symbols::Flame;

const BAR: f32 = 18.;
/// 表里最多列这么多函数。
const ROWS: usize = 100;
/// 函数名在表里最多显示这么多字。
const NAME: usize = 60;

fn table(ui: &mut Ui, sampled: &Sampled) -> Option<String> {
    let total = sampled.total() as f64;
    let mut picked = None;
    Grid::new("hot").striped(true).show(ui, |ui| {
        for head in ["自身", "合计", "函数", "位置"] {
            ui.label(RichText::new(head).color(theme::TEXT_SECONDARY));
        }
        ui.end_row();
        for (name, own, whole, place) in sampled.rows.iter().take(ROWS) {
            ui.label(format!("{:.1}%", *own as f64 / total * 100.));
            ui.label(format!("{:.1}%", *whole as f64 / total * 100.));
            let on = sampled.picked.as_deref() == Some(name);
            let mut shown: String = name.chars().take(NAME).collect();
            if shown.len() < name.len() {
                shown.push('…');
            }
            if ui.selectable_label(on, shown).on_hover_text(name).clicked() {
                picked = Some(name.clone());
            }
            let at = place.as_ref().and_then(|p| {
                let file = p.file.as_deref()?.rsplit(['/', '\\']).next()?;
                Some(format!("{file}:{}", p.line?))
            });
            ui.weak(at.unwrap_or_default());
            ui.end_row();
        }
    });
    picked
}

fn asm(ui: &mut Ui, sampled: &Sampled) {
    match &sampled.asm {
        Ok(text) => {
            for line in text.lines() {
                let hot = line.starts_with("insn") && !line.contains(" self=0.0% ");
                let color = if hot {
                    theme::POWER
                } else if line.starts_with("src") || line.starts_with("at ") {
                    theme::PROCESS
                } else {
                    theme::TEXT_SECONDARY
                };
                ui.label(RichText::new(line).monospace().color(color));
            }
        }
        Err(why) => {
            ui.colored_label(theme::DANGER, why);
        }
    }
}

/// 画一层和它的子层，返回点中的函数。
fn bars(ui: &Ui, node: &Flame, rect: Rect, total: u64) -> Option<String> {
    let mut picked = None;
    let mut left = rect.left();
    for child in &node.children {
        let width = rect.width() * child.samples as f32 / node.samples.max(1) as f32;
        let bar = Rect::from_min_size(pos2(left, rect.top()), vec2(width, BAR - 1.));
        left += width;
        // 窄到看不见的和它里面的都不画。
        if width < 2. {
            continue;
        }
        let response = ui.interact(
            bar,
            ui.id().with((bar.left() as i32, bar.top() as i32)),
            Sense::click(),
        );
        let fill = if response.hovered() {
            theme::ACCENT
        } else {
            theme::ACCENT_DIM
        };
        let painter = ui.painter_at(bar);
        painter.rect_filled(bar, 1., fill);
        painter.text(
            bar.left_center() + vec2(3., 0.),
            Align2::LEFT_CENTER,
            &child.name,
            FontId::proportional(12.),
            theme::TEXT_PRIMARY,
        );
        let share = child.samples as f64 / total as f64 * 100.;
        if response
            .on_hover_text(format!("{}\n{share:.1}%", child.name))
            .clicked()
        {
            picked = Some(child.name.clone());
        }
        let below = Rect::from_min_size(bar.left_top() + vec2(0., BAR), vec2(width, 0.));
        picked = bars(ui, child, below, total).or(picked);
    }
    picked
}

fn depth(node: &Flame) -> usize {
    1 + node.children.iter().map(depth).max().unwrap_or(0)
}

fn flame(ui: &mut Ui, sampled: &Sampled) -> Option<String> {
    ui.label("火焰图：最上面是最外层调用，越宽占的时间越多，点一下看它的汇编。");
    // 程序入口到第一个分叉之间是一长串启动函数，每层都占满，跳过。
    let mut top = &sampled.flame;
    while let [only] = top.children.as_slice() {
        let straight = |n: &Flame| matches!(n.children.as_slice(), [c] if c.samples == n.samples);
        if only.samples != top.samples || !straight(only) {
            break;
        }
        top = only;
    }
    let height = (depth(top) - 1) as f32 * BAR;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    bars(ui, top, rect, sampled.total())
}

pub fn show(root: &mut Ui, sampled: &mut Sampled) {
    let mut picked = None;
    Panel::bottom("flame")
        .resizable(true)
        .default_size(300.)
        .show_inside(root, |ui| {
            ScrollArea::vertical().show(ui, |ui| picked = flame(ui, sampled));
        });
    Panel::right("asm")
        .resizable(true)
        .default_size(560.)
        .show_inside(root, |ui| {
            ScrollArea::both().show(ui, |ui| asm(ui, sampled));
        });
    CentralPanel::default().show_inside(root, |ui| {
        ui.strong(format!(
            "采样 {}，构建 {}",
            sampled.total(),
            sampled.build()
        ));
        ui.weak(format!(
            "在 {} 里找符号和程序。把放它们的文件夹拖进窗口可以换。",
            sampled.folder.display()
        ));
        for problem in sampled.problems() {
            ui.colored_label(theme::POWER, problem);
        }
        ScrollArea::both().show(ui, |ui| {
            picked = table(ui, sampled).or(picked.take());
        });
    });
    if let Some(name) = picked {
        sampled.pick(name);
    }
}
