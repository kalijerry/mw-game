//! 手臂单独换装。只换图，不打断手持物的挥动、拉弓和收起动作。
use super::assets::Assets;
use mw_graphics::voxel::compose::Image;
use mw_scene::voxel::{figure::Style, held::ARM_IMAGES};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
pub(super) struct Sleeves {
    id: String,
    style: Style,
    key: u64,
}

impl Sleeves {
    /// 换物时图片列表重建，换装时只替换末尾的手臂贴图。
    pub(super) fn sync(&mut self, assets: &Assets, images: &mut Vec<Image>, look: (&str, Style)) {
        if self.key != 0 {
            if (self.id.as_str(), self.style) == look {
                return;
            }
            images.truncate(images.len() - ARM_IMAGES.len());
        }
        images.extend(assets.arm(look));
        self.id.clear();
        self.id.push_str(look.0);
        self.style = look.1;
        // 渲染器可以比当前世界活得久，跨世界也不能复用上一套图。
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.key = NEXT.fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn image_key(&self) -> u64 {
        self.key
    }
}
