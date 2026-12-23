//! 把渲染器无关的界面接到 egui：绘制命令画成 egui 图形，egui 输入事件翻译成界面事件。

mod cache;
mod compose;
mod fingers;
mod icons;
mod icons_ui;
mod image;
mod input;
mod input_keys;
mod json;
mod measure;
mod pack_icons;
mod paint;
mod skin;

pub use cache::PaintCache;
pub use icons::{FlatIcons, IconSource};
pub use icons_ui::paint_icon;
pub use input::{KeyBinding, KeyMap, Translator};
pub use measure::{font_id_for, EguiTextMeasure, SEMIBOLD_FONT_FAMILY};
pub use pack_icons::{IconOrigin, IconPixels, PackIcons};
pub use paint::{paint, paint_with_skin};
pub use skin::{
    nine_slice_quads, parse_hex_color, parse_manifest, GuiElement, GuiManifest, GuiSkin,
};
