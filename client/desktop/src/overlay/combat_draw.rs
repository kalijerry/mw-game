//! 轻量战斗反馈 HUD 绘制：受击方向弧、护盾微条与顶部居中精英目标血条。
//!
//! 仅在 `HudInfo.combat` 为 `Some(view)` 且对应子状态活跃时按需绘制，脱战零开销、零残留。
//! 不直接依赖 `mw-combat`；数据全部来自 `mw-play` 的只读快照。

use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_skin, semibold_font, HudPalette};
use egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_play::{CombatHudView, EliteTargetView};
use mw_ui::i18n::{tr, tr_args};
use mw_uipaint::GuiSkin;

const HIT_ARC_RADIUS: f32 = 48.0;
const HIT_ARC_HALF_SPAN: f32 = 0.42;
const HIT_ARC_SEGMENTS: usize = 12;

fn affix_label(id: &str) -> String {
    let key = match id {
        "base:affix_sturdy" => "desk.combat.affix.sturdy",
        "base:affix_swift" => "desk.combat.affix.swift",
        "base:affix_heavy" => "desk.combat.affix.heavy",
        "base:affix_regen" => "desk.combat.affix.regen",
        "base:affix_guard" => "desk.combat.affix.guard",
        "base:affix_fireproof" => "desk.combat.affix.fireproof",
        _ => return id.rsplit(':').next().unwrap_or(id).to_owned(),
    };
    tr(key)
}

/// 绘制本帧战斗反馈 HUD（无活跃状态时零图元输出）。
pub(super) fn draw_combat(
    p: &Painter,
    stage: &mut Stage,
    pal: &HudPalette,
    skin: Option<&GuiSkin>,
    view: Option<&CombatHudView>,
    reduced_motion: bool,
) {
    let Some(view) = view else {
        return;
    };
    let screen = from_layout(stage.screen());
    if screen.width() < 80.0 || screen.height() < 60.0 {
        return;
    }
    if let Some((bearing, strength)) = view.hit_arc {
        draw_hit_arc(p, screen.center(), bearing, strength, pal, reduced_motion);
    }
    if let Some((cur, max, raised)) = view.shield {
        draw_shield_bar(
            p,
            screen.center(),
            cur,
            max,
            raised,
            view.shield_needs_release,
            pal,
            skin,
        );
    }
    if let Some(elite) = &view.elite {
        draw_elite_bar(p, stage, pal, skin, elite);
    }
}

/// 准星外圈 `48pt` 受击方向指示弧（开启「减弱动态效果」时改为静止淡红短标）。
fn draw_hit_arc(
    p: &Painter,
    center: Pos2,
    bearing: f32,
    strength: f32,
    pal: &HudPalette,
    reduced_motion: bool,
) {
    let alpha = if reduced_motion {
        165
    } else {
        (strength.clamp(0.0, 1.0) * 215.0).round() as u8
    };
    if alpha == 0 {
        return;
    }
    let color =
        Color32::from_rgba_unmultiplied(pal.danger.r(), pal.danger.g(), pal.danger.b(), alpha);
    // bearing = 0 为正前方（屏幕正上 -Y），正值向右顺时针旋转。
    let dir = |a: f32| {
        Pos2::new(
            center.x + a.sin() * HIT_ARC_RADIUS,
            center.y - a.cos() * HIT_ARC_RADIUS,
        )
    };
    if reduced_motion {
        let a = Pos2::new(
            center.x + bearing.sin() * (HIT_ARC_RADIUS - 4.0),
            center.y - bearing.cos() * (HIT_ARC_RADIUS - 4.0),
        );
        let b = Pos2::new(
            center.x + bearing.sin() * (HIT_ARC_RADIUS + 4.0),
            center.y - bearing.cos() * (HIT_ARC_RADIUS + 4.0),
        );
        p.line_segment([a, b], Stroke::new(3.0, color));
        return;
    }
    let pts: Vec<Pos2> = (0..=HIT_ARC_SEGMENTS)
        .map(|i| {
            let t = i as f32 / HIT_ARC_SEGMENTS as f32;
            dir(bearing - HIT_ARC_HALF_SPAN + t * HIT_ARC_HALF_SPAN * 2.0)
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(3.5, color)));
}

/// 准星下方的护盾耐久/充能微条（`func.fluid`）。
#[allow(clippy::too_many_arguments)]
fn draw_shield_bar(
    p: &Painter,
    center: Pos2,
    cur: u32,
    max: u32,
    raised: bool,
    needs_release: bool,
    pal: &HudPalette,
    skin: Option<&GuiSkin>,
) {
    if max == 0 || (!raised && !needs_release && cur >= max) {
        return;
    }
    let ratio = (cur as f32 / max as f32).clamp(0.0, 1.0);
    let w = 68.0;
    let h = 6.0;
    let bar = Rect::from_center_size(Pos2::new(center.x, center.y + 24.0), egui::vec2(w, h));
    let skinned =
        skin.is_some_and(|s| s.paint_element_for_look(p, bar, "bar_shield_frame", pal.look, 2.0));
    if !skinned {
        p.rect_filled(bar, pal.r1, pal.surface_recessed);
    }
    let inner = bar.shrink(1.0);
    let fill = Rect::from_min_size(
        inner.min,
        egui::vec2(inner.width() * ratio, inner.height().max(1.0)),
    );
    if fill.width() > 0.0
        && !skin.is_some_and(|s| s.paint_element_for_look(p, fill, "bar_fluid_fill", pal.look, 2.0))
    {
        p.rect_filled(
            fill,
            pal.r1,
            if needs_release { pal.danger } else { pal.fluid },
        );
    }
    if !skinned {
        p.rect_stroke(
            bar,
            pal.r1,
            Stroke::new(
                1.0,
                if needs_release {
                    pal.danger
                } else if raised {
                    pal.fluid
                } else {
                    pal.border_default
                },
            ),
            StrokeKind::Inside,
        );
    }
    let key = if needs_release {
        "desk.combat.shield_release"
    } else if raised {
        "desk.combat.shield_raised"
    } else {
        "desk.combat.shield"
    };
    let text = tr_args(key, &[("cur", &cur.to_string()), ("max", &max.to_string())]);
    p.text(
        Pos2::new(bar.center().x, bar.bottom() + 2.0),
        Align2::CENTER_TOP,
        text,
        mono_font(10.5),
        if needs_release {
            pal.danger
        } else {
            pal.text_secondary
        },
    );
}

/// 顶部居中精英目标血条（在 `Stage` 中自动避让 `look_card`）。
pub(super) fn draw_elite_bar(
    p: &Painter,
    stage: &mut Stage,
    pal: &HudPalette,
    skin: Option<&GuiSkin>,
    elite: &EliteTargetView,
) {
    let screen = from_layout(stage.screen());
    let w = (screen.width() - 32.0).clamp(160.0, 280.0);
    let h = 42.0;
    let want = Rect::from_min_size(
        Pos2::new(((screen.width() - w) * 0.5).floor(), 10.0),
        egui::vec2(w, h),
    );
    let rect = from_layout(stage.place("elite_bar", Layer::Info, to_layout(want), Shift::Down));
    paint_hud_skin(p, rect, pal, skin, "panel_hud", pal.r2, Some(pal.danger));

    p.text(
        Pos2::new(rect.left() + 9.0, rect.top() + 6.0),
        Align2::LEFT_TOP,
        &elite.name,
        semibold_font(p.ctx(), 12.5),
        pal.text_primary,
    );
    let hp_text = tr_args(
        "desk.combat.elite_hp",
        &[
            ("hp", &elite.hp.to_string()),
            ("max", &elite.max_hp.to_string()),
        ],
    );
    p.text(
        Pos2::new(rect.right() - 8.0, rect.top() + 6.5),
        Align2::RIGHT_TOP,
        hp_text,
        mono_font(11.5),
        pal.text_secondary,
    );

    // 词缀短签
    let mut ax = rect.left() + 9.0;
    let ay = rect.top() + 22.0;
    for raw in elite.affixes.iter().take(3) {
        let lbl = affix_label(raw);
        let g = p.layout_no_wrap(lbl, semibold_font(p.ctx(), 10.0), pal.power);
        let chip = Rect::from_min_size(Pos2::new(ax, ay), egui::vec2(g.size().x + 6.0, 13.0));
        if chip.right() > rect.right() - 8.0 {
            break;
        }
        p.rect_filled(chip, pal.r1, pal.surface_recessed);
        p.rect_stroke(
            chip,
            pal.r1,
            Stroke::new(1.0, pal.border_subtle),
            StrokeKind::Inside,
        );
        p.galley(Pos2::new(chip.left() + 3.0, chip.top() + 1.0), g, pal.power);
        ax = chip.right() + 4.0;
    }

    // 底部血量进度条
    let ratio = if elite.max_hp > 0 {
        (elite.hp as f32 / elite.max_hp as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bar = Rect::from_min_size(
        Pos2::new(rect.left() + 8.0, rect.bottom() - 8.0),
        egui::vec2(rect.width() - 16.0, 5.0),
    );
    let skinned_bar =
        skin.is_some_and(|s| s.paint_element_for_look(p, bar, "bar_elite_frame", pal.look, 2.0));
    if !skinned_bar {
        p.rect_filled(bar, 1.0, pal.surface_recessed);
    }
    if ratio > 0.0 {
        let inner = bar.shrink(1.0);
        let fill = Rect::from_min_size(
            inner.min,
            egui::vec2(inner.width() * ratio, inner.height().max(1.0)),
        );
        if !skin.is_some_and(|s| s.paint_element_for_look(p, fill, "bar_warn", pal.look, 2.0)) {
            p.rect_filled(fill, 1.0, pal.danger);
        }
    }
}
