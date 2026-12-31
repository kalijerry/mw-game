//! 按材质包优先顺序准备图标像素，同步查询与后台任务共用。

use super::*;

fn read_first_png(files: &[PathBuf], problems: &RefCell<Vec<String>>) -> Option<RawImage> {
    files.iter().find_map(|path| {
        read_png_rgba(path)
            .map_err(|e| {
                problems
                    .borrow_mut()
                    .push(format!("{}：{e}", path.display()))
            })
            .ok()
    })
}

fn compose_from(
    cell: &OnceCell<Option<PackCompose>>,
    dir: &Path,
    key: &str,
    problems: &RefCell<Vec<String>>,
) -> Option<RawImage> {
    let table = cell
        .get_or_init(|| {
            PackCompose::load(dir)
                .map_err(|e| {
                    problems
                        .borrow_mut()
                        .push(format!("{}：{e}", dir.display()))
                })
                .ok()
                .flatten()
        })
        .as_ref()?;
    table.compose(key, problems).map(raw_square)
}

impl Resolver {
    pub(super) fn resolve_raw(
        &self,
        files: &IconFiles,
        draw: Option<&Draw>,
        problems: &RefCell<Vec<String>>,
    ) -> Option<(IconOrigin, RawImage)> {
        let key = &files.name;
        if let Some(img) = read_first_png(&files.active, problems) {
            return Some((IconOrigin::PackPng, img));
        }
        for (dir, cell) in self.active_packs.iter().zip(&self.compose).rev() {
            if let Some(img) = compose_from(cell, dir, key, problems) {
                return Some((IconOrigin::Composed, img));
            }
        }
        if let Some(px) = draw.and_then(|d| d(key)) {
            return Some((IconOrigin::BlockIcon, raw_square(px)));
        }
        if let Some(dir) = &self.default_pack {
            if let Some(file) = &files.default {
                if let Some(img) = read_first_png(std::slice::from_ref(file), problems) {
                    return Some((IconOrigin::DefaultPack, img));
                }
            }
            if let Some(img) = compose_from(&self.default_compose, dir, key, problems) {
                return Some((IconOrigin::DefaultPack, img));
            }
        }
        self.use_error_texture
            .then(|| (IconOrigin::Error, raw_square(error_pixels(ERROR_ICON_SIDE))))
    }

    pub(super) fn prepare(
        &self,
        files: &IconFiles,
        draw: Option<&Draw>,
        problems: &RefCell<Vec<String>>,
    ) -> Option<PreparedIcon> {
        let (origin, raw) = self.resolve_raw(files, draw, problems)?;
        let image = ColorImage::from_rgba_unmultiplied([raw.width, raw.height], &raw.px);
        Some(PreparedIcon { origin, image })
    }
}
