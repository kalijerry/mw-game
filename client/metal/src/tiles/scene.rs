//! 场景允许整幅图单独指定尺寸。原生数组必须等大，只在上传时转换这些槽位。
use super::{downsample_2x2, TileSet};
use crate::Renderer;
use mw_scene::delivery::materials::TileSet as SceneTiles;

impl Renderer {
    /// 按原来的槽位上传颜色。保留主机上的原图和材质，供完整回放使用。
    pub fn set_scene_tiles(&mut self, tiles: &mut SceneTiles) -> Result<(), String> {
        with_colors(tiles, |colors| self.set_tiles(colors))
    }
}

fn with_colors(
    tiles: &mut SceneTiles,
    upload: impl FnOnce(&TileSet) -> Result<(), String>,
) -> Result<(), String> {
    if !tiles.is_valid() {
        return Err("场景贴图尺寸无效".into());
    }
    let mut colors = TileSet::new(tiles.size, std::mem::take(&mut tiles.layers));
    let mut originals = Vec::new();
    let side = tiles.size as usize;
    for (i, image) in colors.layers.iter_mut().enumerate() {
        if image.len() != side * side * 4 {
            let scaled = square(image, side);
            originals.push((i, std::mem::replace(image, scaled)));
        }
    }
    let result = upload(&colors);
    for (i, image) in originals {
        colors.layers[i] = image;
    }
    tiles.layers = colors.layers;
    result
}

fn square(src: &[u8], target: usize) -> Vec<u8> {
    let side = (src.len() / 4).isqrt();
    if side == target * 2 {
        return downsample_2x2(src, side as u32);
    }
    let mut out = Vec::with_capacity(target * target * 4);
    let sample = |i: usize| ((2 * i + 1) * side) / (2 * target);
    for y in 0..target {
        for x in 0..target {
            let offset = (sample(y) * side + sample(x)) * 4;
            out.extend_from_slice(&src[offset..offset + 4]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_scene::delivery::materials::Surface;

    #[test]
    fn atlas_uses_original_slot_and_restores_source_even_if_upload_fails() {
        let mut tiles = SceneTiles {
            size: 2,
            layers: vec![vec![4; 16], vec![9; 64], vec![5; 4]],
            surfaces: vec![
                Surface::default(),
                Surface {
                    atlas: true,
                    map: vec![1; 64],
                    ..Default::default()
                },
                Surface {
                    atlas: true,
                    ..Default::default()
                },
            ],
        };
        let ptr = tiles.layers[0].as_ptr();
        let original = tiles.clone();
        let result = with_colors(&mut tiles, |colors| {
            assert!(colors.is_valid());
            assert_eq!(colors.layers[0].as_ptr(), ptr);
            assert_eq!(colors.layers, [vec![4; 16], vec![9; 16], vec![5; 16]]);
            Err("模拟上传失败".into())
        });
        assert!(result.is_err());
        assert_eq!(tiles, original);
    }
}
