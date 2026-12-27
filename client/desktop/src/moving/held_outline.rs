//! 第三人称手里物品的轮廓：向第一人称手的 [`Shelf`] 要同一份模型。

use crate::hand::shelf::Shelf;
use mw_scene::voxel::held::{Grip, Quad};
use std::collections::BTreeMap;

/// 托着的小东西缩小一些，长柄工具按原大伸出手去。
const CARRIED: f32 = 0.62;

#[derive(Default)]
pub struct Outline {
    assets: Option<Shelf>,
    made: BTreeMap<String, Vec<Quad>>,
}

impl Outline {
    pub fn of(&mut self, key: &str) -> Vec<Quad> {
        if let Some(quads) = self.made.get(key) {
            return quads.clone();
        }
        // 还没读完时先不画，也不记下来，读好后再拼。
        let shelf = self.assets.get_or_insert_with(Shelf::open);
        if !shelf.done() {
            return Vec::new();
        }
        let quads = self.load(key).unwrap_or_default();
        self.made.insert(key.to_owned(), quads.clone());
        quads
    }

    /// 等材质包读完，离屏摆拍用。
    pub fn wait(&mut self) {
        self.assets.get_or_insert_with(Shelf::open).wait();
    }

    fn load(&self, key: &str) -> Option<Vec<Quad>> {
        let short = key.strip_prefix("base:")?;
        let thing = self.assets.as_ref()?.get()?.item(short, short)?;
        let image = thing.images.first()?;
        let mut quads = thing.quads;
        if Grip::of(&image.px, image.width, image.height) == Grip::Base {
            for p in quads.iter_mut().flat_map(|q| &mut q.pos) {
                *p = p.map(|v| v * CARRIED);
            }
        }
        Some(quads)
    }
}
