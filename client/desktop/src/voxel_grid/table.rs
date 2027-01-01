//! 每种方块在体素网格里的样子：格编码、颜色、发光、贴图和形状。

use super::lamps::lamp_look;
use super::shapes::shape_boxes;
use mw_graphics::grid::{cell, Material, ShapeBox, LAMP_ONLY, LEAFY, SHAPED, SPRIG, WATER};
use mw_graphics::voxel::textures::TileSet;
use mw_play::VoxelGame;
use mw_world::{BlockDef, BlockId, BlockRegistry, Shape};

/// 一层贴图里不透明像素的平均色。
pub fn average(tiles: &TileSet, layer: usize) -> [u8; 3] {
    let mut sum = [0u64; 3];
    let mut count = 0;
    let rgba = tiles.layers.get(layer).map_or(&[][..], Vec::as_slice);
    for pixel in rgba.chunks_exact(4) {
        if pixel[3] > 127 {
            count += 1;
            sum[0] += u64::from(pixel[0]);
            sum[1] += u64::from(pixel[1]);
            sum[2] += u64::from(pixel[2]);
        }
    }
    sum.map(|v| (v / count.max(1)) as u8)
}

/// 一层贴图的材质图平均有几成是金属，0 到 15。没有材质图的不是金属。
fn metal(tiles: &TileSet, layer: usize) -> u8 {
    let map = tiles.surfaces.get(layer).map_or(&[][..], |s| &s.map);
    let sum: usize = map.chunks_exact(4).map(|p| usize::from(p[1])).sum();
    (sum * 15 / (map.len() / 4 * 255).max(1)) as u8
}

/// 一种方块在网格里怎么算：格编码里材质编号以外的标志，不进网格的为 `None`。
/// 整格不透明方块和树叶按贴图进，发光方块按灯色进，盒子拼成的按盒子进，其余当空气。
fn kind(def: &BlockDef) -> Option<u32> {
    let whole = matches!(def.shape, Shape::Full);
    let plain = def.visible && whole && !def.liquid && !def.translucent;
    if def.emission > 0 {
        Some(if plain { 0 } else { LAMP_ONLY })
    } else if plain && def.opaque {
        Some(0)
    } else if plain && def.solid {
        Some(LEAFY)
    } else if def.visible
        && !def.translucent
        && matches!(def.shape, Shape::Boxes(_) | Shape::Parts(_))
    {
        Some(SHAPED)
    } else {
        None
    }
}

/// 当空气的方块里，水面要认得出的那些标志。
fn through(def: &BlockDef) -> u32 {
    match def {
        d if d.emission > 0 => 0,
        d if d.liquid => WATER,
        d if d.visible && !d.solid && !d.translucent => SPRIG,
        _ => 0,
    }
}

/// 里面不散光的整方块。边框按镂空的贴图进网格，倒影里才有玻璃；冰看着是一整块，不进。
fn is_glass(def: &BlockDef, tiles: &TileSet, tile: u16) -> bool {
    let inside = tiles.surfaces.get(usize::from(tile)).and_then(|s| s.inside);
    let whole = def.visible && matches!(def.shape, Shape::Full) && !def.liquid;
    whole && def.translucent && inside.is_some_and(|i| i.cloudy == 0)
}

/// 每种方块在网格里的格编码，按方块编号排列。
pub struct Table {
    cells: Vec<u32>,
    /// 有没有连接臂，有的要逐格看邻居。
    arms: Vec<bool>,
}

impl Table {
    pub fn cell(&self, block: BlockId) -> u32 {
        self.cells.get(block.0 as usize).copied().unwrap_or(0)
    }

    pub fn has_arms(&self, block: BlockId) -> bool {
        self.arms.get(block.0 as usize).copied().unwrap_or(false)
    }
}

/// 属于一次世界加载的格编码、材质表和形状，不含设备资源。
pub(crate) struct Prepared {
    pub(super) table: Table,
    pub(super) materials: Vec<Material>,
    pub(super) shapes: Vec<Vec<ShapeBox>>,
}

/// 材质编号是方块编号加一，0 留给空气。网格固定按 32 像素档取色，不能拿显示档替换。
pub(crate) fn build(game: &VoxelGame) -> Prepared {
    let blocks = game.tile_blocks();
    let (tiles, _) = crate::probe::timed("grid.tiles", || {
        crate::voxel_pack::tiles_at(Some(32), &blocks, &game.tile_names())
    });
    crate::probe::timed("grid.table.assemble", || assemble(game, &blocks, &tiles))
}

fn assemble(game: &VoxelGame, blocks: &[(String, [u16; 6])], tiles: &TileSet) -> Prepared {
    let registry = game.registry();
    let mut table = Table {
        cells: vec![0; registry.len()],
        arms: vec![false; registry.len()],
    };
    let mut materials = vec![Material::default(); registry.len() + 1];
    let mut shapes = Vec::new();
    let slot = |id| game.tile_slot(id);
    for (at, cell) in table.cells.iter_mut().enumerate() {
        let def = u32::try_from(at)
            .ok()
            .and_then(|i| registry.def(BlockId(i)));
        *cell = def.map_or(0, through);
    }
    // 先选出顶面或最大盒子的层，多种方块共用同一层时只算一份反射色和金属比例。
    let mut samples = std::collections::HashMap::new();
    for (name, faces) in blocks {
        let Some(id) = registry.lookup(name) else {
            continue;
        };
        let Some((def, mut flags)) = registry.def(id).and_then(|d| {
            let glass = || is_glass(d, tiles, faces[2]).then_some(LEAFY);
            Some((d, kind(d).or_else(glass)?))
        }) else {
            continue;
        };
        let (Ok(number), Ok(next)) = (u16::try_from(id.0 + 1), u16::try_from(shapes.len())) else {
            continue;
        };
        let at = id.0 as usize;
        let mut layer = usize::from(faces[2]);
        let mut material = Material {
            emission: def.emission,
            // 倒影里的玻璃按连成一片画，逐格框出来会比真的密。
            tiles: def.finish.joins.map_or(*faces, |j| [slot(j.tiles[15]); 6]),
            ..Default::default()
        };
        if flags == LAMP_ONLY {
            material.lamp = Some(lamp_look(def, tiles, faces[2], slot));
            let frame = super::lamps::lamp_frame(def);
            if !frame.is_empty() {
                material.shape = Some(next);
                shapes.push(frame);
            }
            if matches!(&def.shape, Shape::Parts(parts) if parts.boxes().iter().any(|p| p.flame)) {
                flags |= mw_graphics::grid::LAMP_FLAME;
            }
        }
        if flags == SHAPED {
            let boxes = shape_boxes(&def.shape, *faces, slot);
            // 模型的贴图不在方块的六个面上，颜色取最大那个盒子的。
            if let Some(first) = boxes.first() {
                layer = usize::from(first.tiles[2]);
            }
            table.arms[at] = boxes.iter().any(|b| b.arm.is_some());
            material.shape = Some(next);
            shapes.push(boxes);
        }
        let (color, metalness) = *samples
            .entry(layer)
            .or_insert_with(|| (average(tiles, layer), metal(tiles, layer)));
        material.albedo = if def.emission == 0 {
            color
        } else {
            def.emission_color
        };
        // 玻璃的边框贴图常是灰色，透过一格的色光由内部介质给出。
        if flags == LEAFY && is_glass(def, tiles, faces[2]) {
            flags |= mw_graphics::grid::LAMP_GLASS;
        }
        material.metal = metalness;
        table.cells[at] = cell(number, 0, 0) | flags;
        materials[usize::from(number)] = material;
    }
    Prepared {
        table,
        materials,
        shapes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_let_reflections_through_and_torches_only_give_light() {
        let stone = BlockDef::solid("a:stone", 0);
        assert_eq!(kind(&stone), Some(0));
        let leaves = BlockDef {
            opaque: false,
            ..stone.clone()
        };
        assert_eq!(kind(&leaves), Some(LEAFY));
        let torch = BlockDef {
            emission: 14,
            opaque: false,
            shape: Shape::Boxes(Vec::new().into()),
            ..stone.clone()
        };
        assert_eq!(kind(&torch), Some(LAMP_ONLY));
        let stairs = BlockDef {
            shape: Shape::Boxes(Vec::new().into()),
            ..stone.clone()
        };
        assert_eq!(kind(&stairs), Some(SHAPED));
        let glass = BlockDef {
            opaque: false,
            translucent: true,
            ..stone
        };
        assert_eq!(kind(&glass), None);
    }

    #[test]
    fn average_uses_opaque_pixels_and_rounds_down() {
        let pixels = [
            [99, 99, 99, 127],
            [10, 20, 30, 128],
            [13, 25, 37, 255],
            [200, 200, 200, 0],
        ];
        let tiles = TileSet {
            size: 2,
            layers: vec![pixels.concat(), vec![0; 16]],
            surfaces: vec![],
        };
        assert_eq!(average(&tiles, 0), [11, 22, 33]);
        assert_eq!(average(&tiles, 1), [0; 3]);
        assert_eq!(average(&tiles, 2), [0; 3]);
    }

    #[test]
    fn metal_is_the_share_of_metal_texels() {
        use mw_graphics::voxel::surface::Surface;
        let map = [
            [0, 255, 0, 255],
            [0, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 0, 255],
        ];
        let half = Surface::new(Some(map.concat()), 1, 1, Default::default());
        let tiles = TileSet {
            size: 2,
            layers: vec![vec![255; 16]; 2],
            surfaces: vec![Surface::default(), half],
        };
        assert_eq!([0, 1, 2].map(|layer| metal(&tiles, layer)), [0, 7, 0]);
    }

    #[test]
    fn water_and_plants_are_marked_but_never_block_a_ray() {
        let water = BlockDef {
            solid: false,
            opaque: false,
            liquid: true,
            translucent: true,
            ..BlockDef::solid("a:water", 0)
        };
        let weed = BlockDef {
            solid: false,
            opaque: false,
            ..BlockDef::solid("a:weed", 0)
        };
        let glass = BlockDef {
            opaque: false,
            translucent: true,
            ..BlockDef::solid("a:glass", 0)
        };
        let lava = BlockDef {
            emission: 15,
            ..water.clone()
        };
        let marks = [&water, &weed, &glass, &lava].map(through);
        assert_eq!(marks, [WATER, SPRIG, 0, 0]);
        assert!(!marks.into_iter().any(mw_graphics::grid::occupied));
    }
}
