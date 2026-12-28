//! 编辑面板。复用当前服装贴图做一条小色卡，仅在进入编辑时生成。
use super::{drag::Bounds, Catalog, Editor};
use egui::{pos2, vec2, Button, Color32, Rect, TextureHandle, Ui};
use mw_scene::voxel::figure::TILE_NAMES;
use mw_ui::i18n::tr;
use serde_json::json;

pub(super) fn palette(ui: &Ui, catalog: &Catalog, editor: &Editor) -> TextureHandle {
    let tiles = &catalog.tiles[editor.preview.style.key()];
    let size = [16, 16 * TILE_NAMES.len()];
    let mut atlas = egui::ColorImage::filled(size, Color32::GRAY);
    for (i, tile) in tiles.iter().enumerate() {
        if let Some(tile) = tile {
            let image = tile.resized(16);
            for (j, p) in image.px.chunks_exact(4).enumerate() {
                atlas.pixels[256 * i + j] = Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]);
            }
        }
    }
    ui.ctx()
        .load_texture("fitting-palette", atlas, egui::TextureOptions::NEAREST)
}

fn choose(ui: &mut Ui, editor: &mut Editor) {
    let count = editor.parts().len();
    ui.horizontal(|ui| {
        ui.strong(tr("desk.fitting.part"));
        ui.label(format!("{} / {count}", editor.index + 1));
        if ui.button("<").clicked() {
            editor.index = (editor.index + count - 1) % count;
        }
        if ui.button(">").clicked() {
            editor.index = (editor.index + 1) % count;
        }
    });
    let mut index = editor.index;
    egui::ComboBox::from_id_salt("part")
        .width(ui.available_width())
        .selected_text(&editor.labels[index])
        .truncate()
        .show_ui(ui, |ui| {
            for (i, label) in editor.labels.iter().enumerate() {
                ui.selectable_value(&mut index, i, label);
            }
        });
    editor.index = index;
}

fn geometry(ui: &mut Ui, editor: &mut Editor) {
    let Bounds { mut lo, mut hi } = editor.bounds();
    let mut dragging = false;
    let mut changed = false;
    ui.push_id(editor.index, |ui| {
        for (size, key) in [
            (true, "desk.fitting.size"),
            (false, "desk.fitting.position"),
        ] {
            ui.label(tr(key));
            ui.columns(3, |columns| {
                for (i, label) in ["X ", "Y ", "Z "].into_iter().enumerate() {
                    let half = (hi[i] - lo[i]) / 2.;
                    let center = (hi[i] + lo[i]) / 2.;
                    let mut value = if size { half * 2. } else { center };
                    let limit = (160. - half).max(0.);
                    let range = if size {
                        0.01_f64.min(2. * half)..=(2. * (160. - center.abs())).max(2. * half)
                    } else {
                        -limit..=limit
                    };
                    let control = egui::DragValue::new(&mut value)
                        .prefix(label)
                        .speed(0.1)
                        .max_decimals(3)
                        .range(range);
                    let column = &mut columns[i];
                    let response = column.add_sized([column.available_width(), 24.], control);
                    dragging |= response.dragged();
                    if response.changed() && value.is_finite() {
                        let (mid, radius) = if size {
                            (center, value / 2.)
                        } else {
                            (value, half)
                        };
                        lo[i] = mid - radius;
                        hi[i] = mid + radius;
                        changed = true;
                    }
                }
            });
        }
    });
    if changed {
        editor.drag = Some(Bounds { lo, hi });
    }
    if !dragging {
        editor.finish_drag();
    }
}

fn material(ui: &mut Ui, editor: &mut Editor, palette: &TextureHandle) {
    let part = editor.part();
    let multi = part.get("faces").is_some();
    let slot = part["texture"].as_str().filter(|_| !multi);
    let label = |s: &str| tr(&format!("desk.fitting.{s}"));
    ui.horizontal_wrapped(|ui| {
        ui.strong(tr("desk.fitting.material"));
        ui.label(label(slot.unwrap_or("multi")));
    });
    let mut picked = None;
    let n = TILE_NAMES.len() as f32;
    for row in 0..2 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            let side = ((ui.available_width() - 18.) / 7.).clamp(16., 38.);
            for j in 0..7 {
                let i = row * 7 + j;
                let key = TILE_NAMES[i];
                let uv = Rect::from_min_max(pos2(0., i as f32 / n), pos2(1., (i + 1) as f32 / n));
                let image = egui::Image::new((palette.id(), vec2(side - 6., side - 6.))).uv(uv);
                let button = Button::image(image).selected(slot == Some(key));
                ui.spacing_mut().button_padding = vec2(2., 2.);
                if ui
                    .add_sized([side, side], button)
                    .on_hover_text(label(key))
                    .clicked()
                {
                    picked = Some(key);
                }
            }
        });
    }
    if multi {
        ui.small(tr("desk.fitting.all_faces"));
    }
    let mut glow = part["glow"].as_bool().unwrap_or_default();
    if ui.checkbox(&mut glow, tr("desk.fitting.glow")).changed() || picked.is_some() {
        let mut next = part.clone();
        if let Some(key) = picked {
            next.as_object_mut().unwrap().remove("faces");
            next["texture"] = json!(key);
        }
        next["glow"] = json!(glow);
        editor.change(next);
    }
}

pub(super) fn draw(ui: &mut Ui, editor: &mut Editor, atlas: &TextureHandle) {
    if editor.drag.is_some() && !ui.input(|i| i.pointer.primary_down()) {
        editor.finish_drag();
    }
    choose(ui, editor);
    ui.separator();
    geometry(ui, editor);
    ui.label(tr("desk.fitting.axes"));
    ui.separator();
    material(ui, editor, atlas);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("desk.fitting.reset_part")).clicked() {
            editor.reset(false);
        }
        if ui.button(tr("desk.fitting.reset_all")).clicked() {
            editor.reset(true);
        }
    });
}
