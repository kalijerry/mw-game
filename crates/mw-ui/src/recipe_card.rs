//! 统一配方卡片组件：供全屏配方查询页（`RecipeScreen`）与侧栏配方窗口（`RecipeWindow`）共用。
//!
//! 统一工站图标头、最低机器等级徽标、流体液柱槽（复用 `draw_fluid_bar`）、
//! 有/无序标记、缺料 `func_danger` 框线与等宽耗能/功率/时长脚标。

use mw_items::lookup::Availability;
use mw_items::{ItemRegistry, ItemStack, Kind, Recipe};

use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::pixel::{raised, sunken, ART, RAISED, SUNKEN};
use crate::skin::Look;
use crate::theme::*;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO};
use crate::widgets::{
    count_label, draw_fluid_bar, durability_bar, FluidBarOrientation, FluidBarSpec,
};

/// 加工配方的功率：整批能量除以耗时（秒）。
pub(crate) fn power(energy: u32, time_ms: u32) -> String {
    if time_ms == 0 {
        return "0".into();
    }
    let p = f64::from(energy) * 1000.0 / f64::from(time_ms);
    if (p - p.round()).abs() < 0.05 {
        format!("{p:.0}")
    } else {
        format!("{p:.1}")
    }
}

/// 统一配方卡片底面（适配暗色「暮锻」、浅色「瓷昼」与经典外观）。
pub(crate) fn draw_recipe_surface(out: &mut DrawList, r: Rect) {
    out.skin("panel_inset", r, |out| {
        if out.look == Look::Classic {
            raised(out, r, RAISED);
        } else {
            let (tokens, rad) = (out.look.tokens(), Radius::R2.corners());
            out.fill_rounded(r, rad, tokens.surface_elevated);
            out.highlight_edge(r, rad, tokens.border_highlight);
            out.frame_rounded(r, rad, tokens.border_default, 1.0);
        }
    });
}

/// 统一配方物品槽：支持缺料危险底纹+描边与悬停高亮。
pub(crate) fn draw_recipe_slot(
    out: &mut DrawList,
    reg: &ItemRegistry,
    r: Rect,
    stack: Option<ItemStack>,
    missing: bool,
    hover: bool,
) {
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    if classic {
        sunken(out, r, SUNKEN);
    } else {
        let rad = Radius::R1.corners();
        out.fill_rounded(r, rad, tokens.surface_recessed);
        out.frame_rounded(r, rad, tokens.border_subtle, 1.0);
    }
    if let Some(s) = stack {
        if missing {
            out.fill(r.inset(ART), tokens.func_danger.bg);
        }
        out.item(r.inset(3.0), s.item, Color::rgb(reg.get(s.item).color));
        durability_bar(out, reg, r, s);
        count_label(out, r, s.count);
        if missing {
            out.frame(r, tokens.func_danger.fg, 1.5);
        }
    }
    if hover && stack.is_some() {
        out.fill(r.inset(ART), tokens.accent_primary.bg.with_alpha(90));
        out.frame(r, tokens.accent_primary.fg, 1.0);
    }
}

/// 统一配方流体液柱槽：复用 S04 `draw_fluid_bar` 替代旧版首字拼接。
pub(crate) fn draw_recipe_fluid_cell(
    out: &mut DrawList,
    r: Rect,
    fluid_color: Color,
    ml: u64,
    hover: bool,
) {
    let tokens = out.look.tokens();
    let spec = FluidBarSpec {
        orientation: FluidBarOrientation::Vertical,
        amount: ml.max(1) as f32,
        capacity: ml.max(1) as f32,
        fluid_color: Some(fluid_color),
        unit: "",
        empty_hint: "",
        show_label: false,
    };
    draw_fluid_bar(out, r, &spec);
    let label = if ml >= 1000 && ml % 1000 == 0 {
        format!("{}B", ml / 1000)
    } else {
        format!("{ml}")
    };
    let plate = Rect::new(r.x + 2.0, r.bottom() - 13.0, (r.w - 4.0).max(0.0), 11.0);
    out.fill(plate, tokens.surface_recessed.with_alpha(185));
    out.styled_text(
        r.right() - 3.0,
        r.bottom() - 12.5,
        label,
        FONT_MICRO - 1.0,
        FontStyle::MonoNumeric,
        Some((r.w - 4.0).max(8.0)),
        tokens.text_primary,
        Align::Right,
    );
    if hover {
        out.frame(r, tokens.accent_primary.fg, 1.0);
    }
}

/// 统一加工配方脚标：闪电图标 + 等宽时长/耗能/功率读数。
pub(crate) fn draw_process_footer(
    out: &mut DrawList,
    x: f32,
    y: f32,
    max_w: f32,
    time_ms: u32,
    energy: u32,
) {
    let tokens = out.look.tokens();
    let sec = format!("{:.1}", time_ms as f32 / 1000.0);
    let energy_s = energy.to_string();
    let watts = power(energy, time_ms);
    let line = crate::i18n::tr_args(
        "ui.recipe.process",
        &[("sec", &sec), ("energy", &energy_s), ("power", &watts)],
    );
    out.icon(
        Rect::new(x, y + 1.0, 11.0, 11.0),
        IconKind::Power,
        tokens.func_power.fg,
    );
    out.styled_text(
        x + 14.0,
        y,
        line,
        FONT_CAPTION,
        FontStyle::MonoNumeric,
        Some((max_w - 14.0).max(40.0)),
        tokens.text_secondary,
        Align::Left,
    );
}

/// 绘制统一语义可用性胶囊（可合成 / 缺料）。
pub(crate) fn draw_avail_pill(out: &mut DrawList, right: f32, y: f32, craftable: bool) {
    let tokens = out.look.tokens();
    let (key, sem) = if craftable {
        ("ui.recipe.avail.ok", tokens.func_logistics)
    } else {
        ("ui.recipe.avail.missing", tokens.func_danger)
    };
    let text = crate::i18n::tr(key);
    let w = (crate::widgets::text_width_at(&text, FONT_MICRO) + 10.0).clamp(36.0, 96.0);
    let pill = Rect::new(right - w, y, w, 15.0);
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    out.fill_rounded(pill, rad, sem.bg);
    out.frame_rounded(pill, rad, sem.fg.with_alpha(150), 1.0);
    out.styled_text(
        pill.x + pill.w * 0.5,
        pill.y + 2.0,
        text,
        FONT_MICRO,
        FontStyle::Semibold,
        Some(pill.w - 4.0),
        sem.fg,
        Align::Center,
    );
}

/// 在 `(x, y)` 处绘制一张完整配方卡片（供全屏 `RecipeScreen` 使用），成品格靠 `right` 对齐。
#[allow(clippy::too_many_arguments)]
pub fn draw(
    out: &mut DrawList,
    reg: &ItemRegistry,
    r: &Recipe,
    avail: &Availability,
    tier: Option<u8>,
    x: f32,
    y: f32,
    right: f32,
) {
    let tokens = out.look.tokens();
    let step = SLOT_SIZE + SLOT_GAP;
    let card_w = (right - x).max(160.0);
    let per_row = (((card_w - 16.0 - SLOT_SIZE - 26.0) / step).floor() as usize).clamp(1, 4);
    let needs = r.ingredients();
    let rows = needs.len().div_ceil(per_row).max(1);
    let has_process = matches!(r.kind, Kind::Process { .. });
    let card_h = 30.0 + rows as f32 * step + if has_process { 24.0 } else { 10.0 };
    let card = Rect::new(x, y, card_w, card_h);
    draw_recipe_surface(out, card);

    // 工站图标头 + 最低等级徽标 + 可用性胶囊。
    let inner_x = card.x + 8.0;
    let inner_r = card.right() - 8.0;
    let header_y = card.y + 7.0;
    let station_id = reg.id(&r.station);
    if let Some(id) = station_id {
        out.item(
            Rect::new(inner_x, header_y - 1.0, 14.0, 14.0),
            id,
            Color::rgb(reg.get(id).color),
        );
    } else {
        out.icon(
            Rect::new(inner_x, header_y, 13.0, 13.0),
            IconKind::Process,
            tokens.accent_primary.fg,
        );
    }
    let station = station_id.map_or(
        match r.station.as_str() {
            "hand" => crate::i18n::tr("ui.recipe.station.hand"),
            "workbench" => crate::i18n::tr("ui.recipe.station.workbench"),
            other => other.to_string(),
        },
        |id| crate::i18n::item_def_name(reg.get(id)),
    );
    let station = match tier {
        Some(t) => crate::i18n::tr_args(
            "ui.lookup.station_tier",
            &[("station", &station), ("tier", &t.to_string())],
        ),
        None => station,
    };
    out.styled_text(
        inner_x + 18.0,
        header_y,
        station,
        FONT_CAPTION,
        FontStyle::Semibold,
        Some((inner_r - inner_x - 86.0).max(40.0)),
        tokens.accent_primary.fg,
        Align::Left,
    );
    draw_avail_pill(out, inner_r, header_y - 1.0, avail.craftable);

    // 材料槽 + 成品槽。
    let grid_y = card.y + 28.0;
    for (i, need) in needs.iter().enumerate() {
        let rect = Rect::new(
            inner_x + (i % per_row) as f32 * step,
            grid_y + (i / per_row) as f32 * step,
            SLOT_SIZE,
            SLOT_SIZE,
        );
        let missing = avail.missing.iter().any(|m| m.item == need.item);
        draw_recipe_slot(out, reg, rect, Some(*need), missing, false);
    }
    let out_rect = Rect::new(inner_r - SLOT_SIZE, grid_y, SLOT_SIZE, SLOT_SIZE);
    out.icon(
        Rect::new(out_rect.x - 18.0, out_rect.y + 11.0, 14.0, 14.0),
        IconKind::ArrowRight,
        tokens.text_secondary,
    );
    draw_recipe_slot(out, reg, out_rect, Some(r.output), false, false);

    if matches!(r.kind, Kind::Shapeless(_)) {
        out.styled_text(
            inner_r,
            out_rect.bottom() + 2.0,
            crate::i18n::tr("ui.lookup.shapeless"),
            FONT_MICRO,
            FontStyle::Regular,
            Some(80.0),
            tokens.text_secondary,
            Align::Right,
        );
    }
    if let Kind::Process {
        time_ms, energy, ..
    } = &r.kind
    {
        draw_process_footer(
            out,
            inner_x,
            grid_y + rows as f32 * step + 4.0,
            inner_r - inner_x,
            *time_ms,
            *energy,
        );
    }
}
