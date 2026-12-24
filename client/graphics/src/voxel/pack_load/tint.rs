//! 从 `pack_load` 拆出：`tint`、`face_image`、`layer` 等。

use super::*;

impl PackStack {
    pub(super) fn tint(&self, tint: Tint, climate: (f32, f32)) -> [u8; 3] {
        let key = match tint {
            Tint::Grass => "grass",
            Tint::Foliage => "foliage",
            Tint::Water => "water",
        };
        match (self.colormap(key), tint) {
            (Some(map), _) => map.sample_climate(climate.0, climate.1),
            (None, Tint::Water) => [70, 120, 200],
            (None, _) => [255, 255, 255],
        }
    }

    /// The finished image of one block face, tint and overlay included. `None` when the block
    /// or its texture is missing.
    pub fn face_image(
        &self,
        block: &str,
        face: usize,
        size: u32,
        climate: (f32, f32),
    ) -> Option<Image> {
        let look = self.block(block)?.face(face)?;
        self.texture(&look.texture)?;
        Some(self.look_layer(block, &look, size, climate, &mut vec![]))
    }

    pub(in super::super) fn layer(
        &self,
        block: &str,
        face: usize,
        size: u32,
        climate: (f32, f32),
        log: &mut Vec<String>,
    ) -> Image {
        let Some(look) = self.block(block).and_then(|b| b.face(face)) else {
            log.push(format!("{block} 第 {face} 面没有贴图定义"));
            return missing(size);
        };
        self.look_layer(block, &look, size, climate, log)
    }

    pub(in super::super) fn look_layer(
        &self,
        block: &str,
        look: &FaceLook,
        size: u32,
        climate: (f32, f32),
        log: &mut Vec<String>,
    ) -> Image {
        let fetch = |name: &str, log: &mut Vec<String>| {
            let img = self.texture(name).map(|i| i.first_frame().resized(size));
            if img.is_none() {
                log.push(format!("找不到贴图 {name}（{block}）"));
            }
            img
        };
        let Some(mut base) = fetch(&look.texture, log) else {
            return missing(size);
        };
        if let Some(t) = look.tint {
            base = base.tinted(self.tint(t, climate));
        }
        if let Some(over) = look.overlay.as_deref().and_then(|n| fetch(n, log)) {
            let over = match look.overlay_tint {
                Some(t) => over.tinted(self.tint(t, climate)),
                None => over,
            };
            base = base.overlaid(&over);
        }
        base
    }
}
