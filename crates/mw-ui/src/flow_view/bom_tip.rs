//! 纯 BOM 提示行格式化器与工艺链分组展开出口（供工艺树与后续 S05 左栏复用）。

use mw_items::bom::{BomSummary, Craftability, ProcessKind};

pub use super::chain::expand_chain_group;

use crate::draw::{Align, Color, DrawList, Rect};
use crate::i18n::{item_name, tr, tr_args};
use crate::recipe_window::fluid_name;
use crate::theme::{ACCENT, GOOD, TEXT, TEXT_DIM, TEXT_SIZE, TIP_BG, WARN};
use crate::widgets::text_width;

/// 提示行的语义色调，绘制时随当前 [`crate::skin::Look`] 自动映射。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipTone {
    Title,
    Normal,
    Dim,
    Good,
    Warn,
    Accent,
}

impl TipTone {
    /// 映射到 `theme.rs` 语义色，由 [`DrawList`] 按外观自动换色。
    pub const fn color(self) -> Color {
        match self {
            Self::Title | Self::Normal => TEXT,
            Self::Dim => TEXT_DIM,
            Self::Good => GOOD,
            Self::Warn => WARN,
            Self::Accent => ACCENT,
        }
    }
}

/// 单行带语义色调的纯提示数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TipLine {
    pub text: String,
    pub tone: TipTone,
}

fn line(text: String, tone: TipTone) -> TipLine {
    TipLine { text, tone }
}

/// 将稳定物品键或 `fluid:<key>` 转为当前语言显示名。
pub fn key_display_name(key: &str) -> String {
    key.strip_prefix("fluid:")
        .map_or_else(|| item_name(key, key), fluid_name)
}

/// 将工位类别转为当前语言短徽标。
pub fn process_kind_badge(kind: ProcessKind) -> String {
    tr(match kind {
        ProcessKind::Hand => "ui.bom.kind.hand",
        ProcessKind::Workbench => "ui.bom.kind.workbench",
        ProcessKind::Smelter => "ui.bom.kind.smelter",
        ProcessKind::Machine => "ui.bom.kind.machine",
        ProcessKind::VaultPattern => "ui.bom.kind.vault",
        ProcessKind::RawGather => "ui.bom.kind.raw",
    })
}

/// 生成 BOM 悬停提示行：`shift_diff = false` 输出扁平原料总表，`true` 输出按库存池实时标红/标绿的缺口对比行。
pub fn format_bom_tooltip(summary: &BomSummary, shift_diff: bool) -> Vec<TipLine> {
    let head = if shift_diff {
        "ui.bom.tip.diff_title"
    } else {
        "ui.bom.tip.title"
    };
    let mut out = vec![line(tr(head), TipTone::Title)];
    let (sk, st) = match summary.craftability {
        Craftability::ReadyDirect => ("ui.bom.status.direct", TipTone::Good),
        Craftability::ReadyChain => ("ui.bom.status.chain", TipTone::Accent),
        Craftability::Missing => ("ui.bom.status.missing", TipTone::Warn),
    };
    out.push(line(tr(sk), st));
    append_raws(&mut out, summary, shift_diff);
    append_extras(&mut out, summary);
    out
}

fn append_raws(out: &mut Vec<TipLine>, summary: &BomSummary, shift_diff: bool) {
    if summary.raw_materials.is_empty() {
        out.push(line(tr("ui.bom.empty"), TipTone::Dim));
        return;
    }
    for r in &summary.raw_materials {
        let (name, need) = (key_display_name(&r.item_key), r.need.to_string());
        if shift_diff {
            let (have, def) = (r.have.to_string(), r.deficit.to_string());
            let (k, t) = if r.deficit == 0 {
                ("ui.bom.tip.diff_ok", TipTone::Good)
            } else {
                ("ui.bom.tip.diff_short", TipTone::Warn)
            };
            let a = [
                ("name", name.as_str()),
                ("have", &have),
                ("need", &need),
                ("deficit", &def),
            ];
            out.push(line(tr_args(k, &a), t));
        } else {
            let a = [("name", name.as_str()), ("need", &need)];
            out.push(line(tr_args("ui.bom.tip.raw_line", &a), TipTone::Normal));
        }
    }
}

fn append_extras(out: &mut Vec<TipLine>, s: &BomSummary) {
    for c in &s.catalysts {
        let n = key_display_name(&c.item_key);
        let t = if c.missing {
            TipTone::Warn
        } else {
            TipTone::Good
        };
        out.push(line(tr_args("ui.bom.tip.catalyst", &[("name", &n)]), t));
    }
    for d in &s.durability_costs {
        let (n, w, h) = (
            key_display_name(&d.tool_key),
            d.wear_needed.to_string(),
            d.remaining_have.to_string(),
        );
        let t = if d.insufficient {
            TipTone::Warn
        } else {
            TipTone::Dim
        };
        let a = [("name", n.as_str()), ("wear", &w), ("have", &h)];
        out.push(line(tr_args("ui.bom.tip.durability", &a), t));
    }
    for l in &s.leftovers {
        let (n, c) = (key_display_name(&l.item_key), l.count.to_string());
        out.push(line(
            tr_args("ui.bom.tip.leftover", &[("name", &n), ("count", &c)]),
            TipTone::Accent,
        ));
    }
    for r in &s.remainders {
        let (n, c) = (key_display_name(&r.item_key), r.count.to_string());
        out.push(line(
            tr_args("ui.bom.tip.remainder", &[("name", &n), ("count", &c)]),
            TipTone::Dim,
        ));
    }
    if s.cycle_broken {
        let keys = s.cycle_keys.join(" -> ");
        out.push(line(
            tr_args("ui.bom.tip.cycle", &[("keys", &keys)]),
            TipTone::Warn,
        ));
    }
    if s.has_unresolved {
        out.push(line(tr("ui.bom.tip.unresolved"), TipTone::Accent));
    }
    if s.total_time_ms > 0 || s.total_energy > 0 {
        let sec = format!("{:.1}", s.total_time_ms as f64 / 1000.0);
        let en = s.total_energy.to_string();
        out.push(line(
            tr_args("ui.bom.summary.cost", &[("sec", &sec), ("energy", &en)]),
            TipTone::Dim,
        ));
    }
}

/// 将带色调的 [`TipLine`] 绘制为遵循当前外观的悬停提示框。
pub fn draw_bom_tooltip(out: &mut DrawList, lines: &[TipLine], x: f32, y: f32, screen: (f32, f32)) {
    if lines.is_empty() {
        return;
    }
    let w = lines
        .iter()
        .map(|l| text_width(&l.text))
        .fold(0.0, f32::max)
        + 14.0;
    let h = 8.0 + 16.0 * lines.len() as f32;
    let tx = if x + 14.0 + w > screen.0 {
        (x - 14.0 - w).max(0.0)
    } else {
        x + 14.0
    };
    let ty = if y + 14.0 + h > screen.1 {
        (y - 14.0 - h).max(0.0)
    } else {
        y + 14.0
    };
    let tokens = out.look.tokens();
    let rad = if out.look == crate::skin::Look::Classic {
        crate::tokens::Radius::R0.corners()
    } else {
        crate::tokens::Radius::R2.corners()
    };
    let r = Rect::new(tx, ty, w, h);
    out.fill_rounded(r, rad, tokens.surface_elevated.with_alpha(TIP_BG.3));
    out.frame_rounded(r, rad, tokens.accent_primary.border, 1.0);
    for (i, l) in lines.iter().enumerate() {
        out.text(
            tx + 7.0,
            ty + 4.0 + 16.0 * i as f32,
            &l.text,
            TEXT_SIZE,
            l.tone.color(),
            Align::Left,
        );
    }
}
