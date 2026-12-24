//! 从 `pack_icons` 拆出：`compose_from`、`resolve_raw`、`upload` 等。

use super::*;

impl IconSource for PackIcons {
    fn paint(&self, painter: &Painter, rect: Rect, item: ItemId, color: Color32) {
        match self.texture(item) {
            Some(t) => {
                let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(t.id(), rect.shrink(1.0), uv, Color32::WHITE);
            }
            None => self.fallback.paint(painter, rect, item, color),
        }
    }
}

impl PackIcons {
    pub(super) fn compose_from(
        &self,
        cell: &OnceCell<Option<PackCompose>>,
        dir: &Path,
        key: &str,
    ) -> Option<RawImage> {
        let table = cell
            .get_or_init(|| {
                PackCompose::load(dir)
                    .map_err(|e| {
                        self.problems
                            .borrow_mut()
                            .push(format!("{}：{e}", dir.display()))
                    })
                    .ok()
                    .flatten()
            })
            .as_ref()?;
        table.compose(key, &self.problems).map(raw_square)
    }

    pub(super) fn resolve_raw(
        &self,
        key: &str,
        active_files: &[PathBuf],
        default_file: Option<&Path>,
    ) -> Option<(IconOrigin, RawImage)> {
        if let Some(img) = self.read_first_png(active_files) {
            return Some((IconOrigin::PackPng, img));
        }
        for (dir, cell) in self.active_packs.iter().zip(&self.compose).rev() {
            if let Some(img) = self.compose_from(cell, dir, key) {
                return Some((IconOrigin::Composed, img));
            }
        }
        if let Some(px) = self.draw.as_ref().and_then(|d| d(key)) {
            return Some((IconOrigin::BlockIcon, raw_square(px)));
        }
        if let Some(default_dir) = &self.default_pack {
            if let Some(file) = default_file {
                if let Some(img) = self.read_first_png(&[file.to_path_buf()]) {
                    return Some((IconOrigin::DefaultPack, img));
                }
            }
            if let Some(img) = self.compose_from(&self.default_compose, default_dir, key) {
                return Some((IconOrigin::DefaultPack, img));
            }
        }
        self.use_error_texture
            .then(|| (IconOrigin::Error, raw_square(error_pixels(ERROR_ICON_SIDE))))
    }

    pub(super) fn upload(&self, slot: &Slot) -> Option<TextureHandle> {
        let (origin, raw) =
            self.resolve_raw(&slot.name, &slot.files, slot.default_file.as_deref())?;
        slot.origin.set(Some(origin));
        let image = ColorImage::from_rgba_unmultiplied([raw.width, raw.height], &raw.px);
        let name = format!("item/{}", slot.name);
        Some(self.ctx.load_texture(name, image, TextureOptions::NEAREST))
    }

    /// 损坏或缺失的图标文件跳过，原因攒在这里，由调用方取走并决定是否记录。
    pub fn take_problems(&self) -> Vec<String> {
        self.problems.take()
    }

    /// 这个物品是否有图片图标，没有的画平面图标。会立即读取它的图标。
    pub fn has(&self, item: ItemId) -> bool {
        self.texture(item).is_some()
    }

    /// 已经读进来的图标数。
    pub fn loaded(&self) -> usize {
        let done = |s: &&Slot| s.texture.get().is_some_and(Option::is_some);
        self.slots.values().filter(done).count()
    }
}
