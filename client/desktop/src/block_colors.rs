//! 地图和远景用的方块颜色：当前材质包里每种方块顶面贴图（含染色和叠加层）的平均色。
//!
//! 画面装好纹理数组时 [`publish`] 一次；没装过（单元测试、无画面）时表是空的，
//! 读的一方退回 [`mw_map::color_of`] 的手写表。只在主线程读写，后台线程拿 [`current`] 的一份。

use mw_graphics::voxel::textures::TileSet;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// 方块名到颜色。
#[derive(Default)]
pub struct BlockColors {
    colors: HashMap<String, [u8; 3]>,
    /// 仅安装远景时构建，普通地图无需生成缩小层。
    pub atlas: Arc<mw_horizon::SurfaceAtlas>,
}

impl BlockColors {
    /// 从装好的纹理数组算。`blocks` 是方块名和六个面的贴图层号；
    /// 0 号层是缺失贴图，整层透明的也算不出颜色，这两种不记。
    pub fn from_tiles(blocks: &[(String, [u16; 6])], tiles: &TileSet) -> Self {
        const UP: usize = 2;
        Self {
            colors: blocks
                .iter()
                .filter(|(_, faces)| faces[UP] != 0)
                .filter_map(|(name, faces)| {
                    let layer = tiles.layers.get(usize::from(faces[UP]))?;
                    Some((name.clone(), average(layer)?))
                })
                .collect(),
            atlas: Arc::default(),
        }
    }

    /// 与地表色表使用同一份材质包和六面编号。
    pub fn for_horizon(blocks: &[(String, [u16; 6])], tiles: &TileSet) -> Self {
        Self {
            atlas: Arc::new(mw_horizon::SurfaceAtlas::new(
                blocks,
                tiles.size,
                &tiles.layers,
            )),
            ..Self::from_tiles(blocks, tiles)
        }
    }

    /// 方块 `name` 在地图上的颜色。
    pub fn of(&self, name: &str) -> [u8; 3] {
        self.get(name).unwrap_or_else(|| mw_map::color_of(name))
    }

    /// 材质包给出的颜色，没有时为 `None`。
    pub fn get(&self, name: &str) -> Option<[u8; 3]> {
        self.colors.get(name).copied()
    }
}

/// RGBA 像素里不透明部分的平均色。
fn average(rgba: &[u8]) -> Option<[u8; 3]> {
    let mut sum = [0u64; 3];
    let mut count = 0;
    for pixel in rgba.chunks_exact(4).filter(|p| p[3] > 127) {
        count += 1;
        for (total, &v) in sum.iter_mut().zip(pixel) {
            *total += u64::from(v);
        }
    }
    (count > 0).then(|| sum.map(|v| (v / count) as u8))
}

thread_local! {
    static CURRENT: RefCell<Arc<BlockColors>> = RefCell::default();
}

/// 换上一张新表。
pub fn publish(colors: BlockColors) {
    CURRENT.set(Arc::new(colors));
}

/// 眼下这张表。换过表后返回的是另一个 `Arc`。
pub fn current() -> Arc<BlockColors> {
    CURRENT.with_borrow(Arc::clone)
}

#[cfg(all(test, feature = "factory"))]
mod tests {
    use super::*;

    /// 默认材质包里，关键词表分不开的方块现在颜色不同，草地是染过色的绿。
    #[test]
    fn colors_come_from_the_pack_top_faces() {
        let game = crate::test_game::blank(&crate::voxel_pack::models().0);
        let blocks = game.tile_blocks();
        let (tiles, _) = crate::voxel_pack::tiles_at(Some(32), &blocks, &game.tile_names());
        let colors = BlockColors::from_tiles(&blocks, &tiles);
        let grass = colors.get("base:grass").unwrap();
        assert!(grass[1] > grass[0] && grass[1] > grass[2], "{grass:?}");
        assert!(colors.get("base:water").is_some());
        assert_ne!(colors.of("base:planks"), colors.of("base:stone"));
        assert_eq!(colors.of("base:no_such"), mw_map::color_of("base:no_such"));
    }

    #[test]
    fn a_fully_transparent_layer_has_no_color() {
        assert_eq!(average(&[9, 9, 9, 0]), None);
        assert_eq!(
            average(&[10, 20, 30, 255, 90, 90, 90, 0]),
            Some([10, 20, 30])
        );
    }
}
