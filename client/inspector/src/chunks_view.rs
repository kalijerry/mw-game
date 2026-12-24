//! 区块流水线平面图界面：按状态上色、悬浮看坐标与停留时间、点击看分阶段耗时与失败原因。

use crate::chunks::{fmt_dur, stage_color, Chunks};
use crate::theme;
use egui::{
    pos2, vec2, Align2, ComboBox, FontId, Grid, Rect, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, Ui,
};
use mw_optrace::chunks::{ChunkRecord, ChunkStage};

fn toolbar(ui: &mut Ui, chunks: &mut Chunks) {
    ui.horizontal_wrapped(|ui| {
        ui.label("切片 Y 层");
        if ui.small_button("-").clicked() {
            chunks.layer_y -= 1;
        }
        ui.strong(chunks.layer_y.to_string());
        if ui.small_button("+").clicked() {
            chunks.layer_y += 1;
        }
        if ui.small_button("中心层").clicked() {
            chunks.layer_y = chunks.capture.center[1];
        }
        ui.separator();
        let selected_label = chunks.filter.map_or("全部状态", ChunkStage::label);
        ComboBox::from_id_salt("chunk_stage_filter")
            .selected_text(selected_label)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chunks.filter, None, "全部状态");
                for stage in ChunkStage::ALL {
                    ui.selectable_value(&mut chunks.filter, Some(stage), stage.label());
                }
            });
        ui.separator();
        ui.label("格大小");
        ui.add(
            egui::DragValue::new(&mut chunks.cell_px)
                .range(12.0..=48.0)
                .suffix(" 像素"),
        );
        ui.separator();
        if ui.button("复制文本给 AI").clicked() {
            chunks.copy();
        }
        match &chunks.clip.copied {
            Some(Ok(())) => ui.weak("已复制"),
            Some(Err(e)) => ui.weak(format!("复制不了（{e}），改用 --text")),
            None => ui.weak(""),
        };
    });
}

fn summary_bar(ui: &mut Ui, chunks: &Chunks) {
    let counts = chunks.capture.stage_counts();
    let t = &chunks.capture.traffic;
    ui.horizontal_wrapped(|ui| {
        ui.label(format!(
            "中心 ({}, {}, {}) · 视距 {}×{}",
            chunks.capture.center[0],
            chunks.capture.center[1],
            chunks.capture.center[2],
            chunks.capture.radius_h,
            chunks.capture.radius_v
        ));
        ui.separator();
        ui.label(format!("请求 {}", t.asked));
        ui.label(format!("收到 {}", t.received));
        if t.unreadable > 0 {
            ui.colored_label(theme::DANGER, format!("读不出 {}", t.unreadable));
        }
        if t.rejected > 0 {
            ui.colored_label(theme::POWER, format!("被拒 {}", t.rejected));
        }
        if t.busy > 0 {
            ui.colored_label(theme::POWER, format!("忙/超时 {}", t.busy));
        }
        if t.failed > 0 || counts[ChunkStage::Failed.index()] > 0 {
            ui.colored_label(
                theme::DANGER,
                format!("装不上 {}", counts[ChunkStage::Failed.index()]),
            );
        }
        ui.label(format!(
            "排队 {} · 在途 {} · 冷却 {}",
            t.queued, t.flying, t.cooling
        ));
    });
}

fn legend(ui: &mut Ui, chunks: &mut Chunks) {
    let counts = chunks.capture.stage_counts();
    ui.horizontal_wrapped(|ui| {
        for stage in ChunkStage::ALL {
            let color = stage_color(stage);
            let active = chunks.filter == Some(stage);
            let text = format!("{}({})", stage.label(), counts[stage.index()]);
            ui.label(RichText::new("■").color(color));
            if ui.selectable_label(active, text).clicked() {
                chunks.filter = if active { None } else { Some(stage) };
            }
        }
    });
}

fn draw_grid(ui: &mut Ui, chunks: &mut Chunks) {
    let radius = chunks.capture.radius_h.clamp(1, 24) as i64;
    let side = (radius * 2 + 1) as f32;
    let cell = chunks.cell_px.clamp(12.0, 48.0);
    let size = vec2(side * cell, side * cell);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, theme::BG_DEEP);

    let cx = chunks.capture.center[0];
    let cz = chunks.capture.center[2];
    let mut hovered: Option<ChunkRecord> = None;
    let pointer = response.hover_pos();

    for dz in -radius..=radius {
        for dx in -radius..=radius {
            let x = cx + dx;
            let z = cz + dz;
            let rec = chunks.at(x, z);
            let col = (dx + radius) as f32;
            let row = (dz + radius) as f32;
            let tile = Rect::from_min_size(
                pos2(
                    rect.left() + col * cell + 1.0,
                    rect.top() + row * cell + 1.0,
                ),
                vec2(cell - 2.0, cell - 2.0),
            );
            let dimmed = chunks.filter.is_some_and(|f| f != rec.stage);
            let fill = if dimmed {
                theme::SURFACE_RECESSED
            } else {
                stage_color(rec.stage)
            };
            painter.rect_filled(tile, 2.0, fill);

            if rec.stage == ChunkStage::Failed {
                painter.rect_stroke(
                    tile,
                    2.0,
                    Stroke::new(2.0, theme::TEXT_PRIMARY),
                    StrokeKind::Inside,
                );
                painter.text(
                    tile.center(),
                    Align2::CENTER_CENTER,
                    "!",
                    FontId::proportional((cell * 0.55).max(10.0)),
                    theme::TEXT_ON_ACCENT,
                );
            } else if rec.is_stalled() {
                painter.rect_stroke(
                    tile,
                    2.0,
                    Stroke::new(1.5, theme::POWER),
                    StrokeKind::Inside,
                );
            }

            if dx == 0 && dz == 0 && chunks.layer_y == chunks.capture.center[1] {
                painter.circle_stroke(
                    tile.center(),
                    (cell * 0.28).max(3.0),
                    Stroke::new(1.5, theme::TEXT_PRIMARY),
                );
            }

            if chunks.selected == Some([x, chunks.layer_y, z]) {
                painter.rect_stroke(
                    tile,
                    2.0,
                    Stroke::new(2.0, theme::BORDER_FOCUS),
                    StrokeKind::Outside,
                );
            }

            if pointer.is_some_and(|p| tile.contains(p)) {
                hovered = Some(rec);
            }
        }
    }

    if let Some(rec) = hovered {
        let tip = if rec.reason.is_empty() {
            format!(
                "区块 ({}, {}, {})\n状态：{}\n本步停留：{}",
                rec.pos[0],
                rec.pos[1],
                rec.pos[2],
                rec.stage.label(),
                fmt_dur(rec.stuck_us)
            )
        } else {
            format!(
                "区块 ({}, {}, {})\n状态：{}\n本步停留：{}\n原因：{}",
                rec.pos[0],
                rec.pos[1],
                rec.pos[2],
                rec.stage.label(),
                fmt_dur(rec.stuck_us),
                rec.reason
            )
        };
        if response.clicked() {
            chunks.selected = Some(rec.pos);
        }
        response.on_hover_text(tip);
    }
}

fn details(ui: &mut Ui, chunks: &Chunks) {
    let Some(pos) = chunks.selected else {
        ui.weak("点击平面图上的任意区块查看状态、原因和各步耗时。");
        return;
    };
    let rec = chunks.capture.record_at(pos);
    ui.strong(format!(
        "区块 ({}, {}, {}) · {}",
        pos[0],
        pos[1],
        pos[2],
        rec.stage.label()
    ));
    ui.label(format!(
        "当前停留：{} · 累计耗时：{}",
        fmt_dur(rec.stuck_us),
        fmt_dur(rec.total_us)
    ));
    if rec.is_stalled() {
        ui.colored_label(
            theme::POWER,
            "提示：该区块停留已超过 2 秒阈值，请检查上游队列或网络丢包。",
        );
    }
    if !rec.reason.is_empty() {
        ui.colored_label(theme::DANGER, format!("原因：{}", rec.reason));
    }
    ui.add_space(4.0);
    Grid::new("chunk_steps").striped(true).show(ui, |ui| {
        for head in ["阶段", "耗时"] {
            ui.label(RichText::new(head).color(theme::TEXT_SECONDARY));
        }
        ui.end_row();
        for stage in ChunkStage::ALL {
            let Some(us) = rec.steps_us[stage.index()] else {
                continue;
            };
            ui.label(stage.label());
            ui.label(fmt_dur(us));
            ui.end_row();
        }
    });
}

/// 渲染区块流水线平面图页面。
pub fn show(ui: &mut Ui, chunks: &mut Chunks) {
    toolbar(ui, chunks);
    summary_bar(ui, chunks);
    legend(ui, chunks);
    ui.separator();
    let map_h = (ui.available_height() * 0.65).max(200.0);
    ScrollArea::both()
        .id_salt("chunk_grid")
        .max_height(map_h)
        .auto_shrink([false, false])
        .show(ui, |ui| draw_grid(ui, chunks));
    ui.separator();
    ScrollArea::vertical()
        .id_salt("chunk_details")
        .show(ui, |ui| details(ui, chunks));
}
