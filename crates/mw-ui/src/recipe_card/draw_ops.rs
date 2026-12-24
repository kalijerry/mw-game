//! 从 `recipe_card` 拆出：`draw`。

use super::*;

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
