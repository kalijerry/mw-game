//! 试衣间的独立预览会话。切换、重读和离开不改世界，只有应用才提交稳定标识。
mod catalog;
mod controls;
mod drag;
mod editor;
mod mannequin;
mod model_pack;
mod personal;
mod raster;
mod ui;

use catalog::Catalog;
use editor::Editor;
use mannequin::Mannequin;
use mw_graphics::voxel::compose::Image;
use mw_scene::voxel::figure::{FigureBook, Style};
use std::collections::HashMap;
use std::path::PathBuf;
pub use ui::Window;

/// 只在读入局内模型时装入本机方案与外部模型包。
pub(crate) fn load_personal(book: &mut FigureBook, warnings: &mut Vec<String>) {
    if let Ok(root) = crate::storage::directory() {
        warnings.extend(personal::load(&root, book, |_, _| {}));
    }
}

/// 载入 `<存档目录>/player_models/*.zip` 的模型定义与自定义贴图槽位。
pub(crate) fn load_model_packs(
    models: &mut mw_scene::voxel::models::Models,
    warnings: &mut Vec<String>,
) {
    let Ok(root) = crate::storage::directory() else {
        return;
    };
    let (packs, pack_warnings) = model_pack::load_dir(&root, &mut models.figures);
    warnings.extend(pack_warnings);
    let mut icons = Vec::new();
    for (id, info) in packs {
        for slot in info.tiles.keys() {
            icons.push(serde_json::json!({
                "key": format!("player_pack:{id}:{slot}"),
                "texture": format!("player_pack/{id}/{slot}"),
            }));
        }
    }
    if !icons.is_empty() {
        let json = serde_json::json!({ "icons": icons }).to_string();
        if let Err(err) = models.add_icons(&json) {
            warnings.push(format!("player_models 图标登记失败：{err}"));
        }
    }
}

/// 按 `player_pack/<id>/<slot>` 槽位表从存档目录读取自定义贴图图像。
pub(crate) fn player_pack_images(named: &[(u16, String)]) -> HashMap<u16, Image> {
    if !named.iter().any(|(_, n)| n.starts_with("player_pack/")) {
        return HashMap::new();
    }
    let Ok(root) = crate::storage::directory() else {
        return HashMap::new();
    };
    model_pack::load_images_for(&root, named)
}

/// 预览动作只传给试衣间自己的样板人。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    #[default]
    Idle,
    Run,
    Jump,
}

/// 一次试穿持有一份目录和一具样板人。绘制后不缓存几何体。
pub struct Room {
    catalog: Catalog,
    selected: String,
    actor: Mannequin,
    editor: Option<Editor>,
    yaw: f32,
    zoom: f32,
}

impl Room {
    /// 自下而上读取本机包，失效的历史选择退回内置款。
    pub fn open(layers: &[PathBuf], preferred: &str) -> Result<Self, String> {
        let catalog = Catalog::read(layers, None)?;
        Ok(Self::with_catalog(catalog, preferred))
    }

    /// 指定本机用户目录。独立预览和无头交互可使用隔离的目录。
    pub fn open_in(layers: &[PathBuf], preferred: &str, root: PathBuf) -> Result<Self, String> {
        let catalog = Catalog::read(layers, Some(root))?;
        Ok(Self::with_catalog(catalog, preferred))
    }

    fn with_catalog(catalog: Catalog, preferred: &str) -> Self {
        let mut room = Self {
            catalog,
            selected: Style::default().key().to_owned(),
            actor: Mannequin::default(),
            editor: None,
            yaw: 0.32,
            zoom: 1.,
        };
        room.select(preferred);
        room
    }

    /// 失败保持原目录、选择、机位及动作。
    pub fn reload(&mut self, layers: &[PathBuf]) -> Result<(), String> {
        if self.editor.is_some() {
            return Err(mw_ui::i18n::tr("desk.fitting.finish"));
        }
        self.replace(Catalog::read(layers, self.catalog.root.clone())?);
        Ok(())
    }

    fn replace(&mut self, catalog: Catalog) {
        self.catalog = catalog;
        if !self.ids("").any(|id| id == self.selected) {
            self.selected = Style::default().key().to_owned();
        }
        self.actor = Mannequin::default();
    }

    /// 按稳定标识搜索，包括内置款。匹配不依赖本机语言。
    pub fn ids<'a>(&'a self, search: &str) -> impl Iterator<Item = &'a str> + 'a {
        let query = search.trim().to_ascii_lowercase();
        Style::ALL
            .into_iter()
            .map(|style| -> &'a str { style.key() })
            .chain(self.catalog.book.outfits().map(|(id, _)| id))
            .filter(move |id| id.contains(&query))
    }

    fn label(&self) -> String {
        self.catalog.book.outfit(&self.selected).map_or_else(
            || mw_ui::i18n::tr(&format!("desk.outfit.{}", self.selected)),
            |item| item.name.clone(),
        )
    }

    /// 当前试穿的标识。
    pub fn selected(&self) -> &str {
        &self.selected
    }

    /// 读取目录时收集到的跳过/损坏/超限提示。
    pub fn warnings(&self) -> &[String] {
        &self.catalog.warnings
    }

    /// 外部模型包的作者（仅显示，不作验证）。
    pub fn author(&self, id: &str) -> Option<&str> {
        self.catalog.packs.get(id).map(|p| p.author.as_str())
    }

    /// 仅成功找到的标识可试穿。
    pub fn select(&mut self, id: &str) -> bool {
        if self.editor.is_some() || !self.ids("").any(|key| key == id) {
            return false;
        }
        if id != self.selected {
            self.selected = id.to_owned();
            self.actor = Mannequin::default();
        }
        true
    }

    /// 设置取景角度与镜头倍率。
    pub fn camera(&mut self, radians: f32, zoom: f32) {
        if radians.is_finite() && zoom.is_finite() {
            self.yaw = radians.rem_euclid(std::f32::consts::TAU);
            self.zoom = zoom.clamp(0.45, 2.);
        }
    }

    /// 取一帧着装后的图像。样板人和材质槽与游戏里使用同一份定义。
    pub fn picture(&mut self, action: Motion, dt: f32) -> egui::ColorImage {
        let id = self.selected();
        let outfit = self
            .editor
            .as_ref()
            .map(|editor| &editor.preview)
            .or_else(|| self.catalog.book.outfit(id))
            .cloned();
        let style = outfit.as_ref().map_or_else(
            || {
                Style::ALL
                    .into_iter()
                    .find(|s| s.key() == id)
                    .unwrap_or_default()
            },
            |look| look.style,
        );
        let tiles = self.catalog.tiles_for(id, style);
        let (mut meshes, rise) = self
            .actor
            .frame(&self.catalog.book, outfit, style, action, dt);
        if let Some(editor) = &self.editor {
            editor.preview_drag(&mut meshes);
        }
        raster::draw(
            &meshes,
            &tiles,
            self.yaw,
            self.zoom,
            rise,
            self.editor.as_mut().map(|editor| {
                let count = editor.parts().len();
                (&mut editor.selection, &mut editor.index, count)
            }),
        )
    }

    /// 由宿主提交试穿结果。取消时直接丢弃会话。
    pub fn apply(&self, save: impl FnOnce(&str) -> Result<(), String>) -> Result<(), String> {
        if self.editor.is_some() {
            return Err(mw_ui::i18n::tr("desk.fitting.finish"));
        }
        save(self.selected())
    }
}

#[cfg(test)]
mod tests;
