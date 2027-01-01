//! 只取基础层，沿用游戏现有材质的粗糙度、发光、法线和高度编码。
use super::pool::words;
use mw_graphics::voxel::surface;
use mw_scene::delivery::materials::{Surface, TileSet};
use std::collections::HashMap;

// 放大的像素画常有许多相同的 2×2 色块。逐层核对全部通道，任一像素不同时即停止。
// 三张图独立存边长，最近点采样的每一个结果都与原图一致。
fn plane(data: &mut Vec<u32>, bytes: &[u8], side: u32) -> Result<[u32; 2], String> {
    if side > 16 {
        let stride = side as usize * 4;
        let same = bytes.chunks_exact(stride * 2).all(|pair| {
            let (a, b) = pair.split_at(stride);
            a == b && a.chunks_exact(8).all(|p| p[..4] == p[4..])
        });
        if same {
            let mut small = Vec::with_capacity(bytes.len() / 4);
            for row in bytes.chunks_exact(stride).step_by(2) {
                for p in row.chunks_exact(8) {
                    small.extend_from_slice(&p[..4]);
                }
            }
            return plane(data, &small, side / 2);
        }
    }
    Ok([append(data, bytes)?, side])
}

fn append(data: &mut Vec<u32>, bytes: &[u8]) -> Result<u32, String> {
    if data.len() + bytes.len() / 4 > (u32::MAX / 4) as usize {
        return Err("材质超出可用地址范围".into());
    }
    let offset = data.len() as u32;
    data.extend(words(bytes));
    Ok(offset)
}

pub(super) fn build(tiles: &TileSet, cracks: &[Vec<u8>]) -> Result<Vec<u32>, String> {
    if !tiles.is_valid() || tiles.layers.len() > 65536 {
        return Err("材质槽或颜色图尺寸无效".into());
    }
    let mut data = vec![0; (tiles.layers.len() + cracks.len()) * 8];
    let mut colors = HashMap::new();
    let mut maps = HashMap::new();
    for (i, rgba) in tiles.layers.iter().enumerate() {
        let base = i * 8;
        let side = (rgba.len() / 4).isqrt() as u32;
        if !side.is_power_of_two() || side > 16384 {
            return Err("材质边长无效".into());
        }
        let [color, width] = if let Some(&at) = colors.get(rgba) {
            at
        } else {
            let at = plane(&mut data, rgba, side)?;
            colors.insert(rgba, at);
            at
        };
        data[base] = color;
        data[base + 1] = width;
        let Some(s) = tiles.surfaces.get(i) else {
            continue;
        };
        data[base + 4] = s.emission.into();
        data[base + 5] = s.family as u32 | (s.translucency as u32) << 8;
        data[base + 6] = s.texel;
        data[base + 7] = s.blocks;
        if s.map.len() != rgba.len() {
            continue;
        }
        // 高度梯度取决于相邻的透明度。颜色不同而覆盖相同的槽可以共享处理结果。
        let cover: Vec<_> = rgba.chunks_exact(4).map(|p| p[3]).collect();
        let key = (s, cover);
        let [[material, map_width], [detail, detail_width]] = if let Some(&at) = maps.get(&key) {
            at
        } else {
            let corrected;
            let src = if s.texel > 0
                && s.texel <= side
                && s.blocks > 0
                && (s.normals.is_empty() || s.normals.len() == rgba.len())
            {
                s
            } else {
                corrected = Surface {
                    texel: s.texel.clamp(1, side),
                    blocks: s.blocks.max(1),
                    normals: if s.normals.len() == rgba.len() {
                        s.normals.clone()
                    } else {
                        Vec::new()
                    },
                    ..s.clone()
                };
                &corrected
            };
            let levels = surface::base_level(src, &key.1, side);
            let at = [
                plane(&mut data, &levels.material[0], side)?,
                plane(&mut data, &levels.detail[0], side)?,
            ];
            maps.insert(key, at);
            at
        };
        data[base + 2] = material;
        data[base + 3] = detail;
        data[base + 4] |= map_width << 16;
        data[base + 5] |= detail_width << 16;
    }
    for (stage, layer) in cracks.iter().enumerate() {
        let base = (tiles.layers.len() + stage) * 8;
        data[base] = append(&mut data, layer)?;
        data[base + 1] = (layer.len() / 4).isqrt() as u32;
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_repeated_pixels_keep_every_channel() {
        let mut rgba = Vec::new();
        for y in 0..64u8 {
            for x in 0..64u8 {
                rgba.extend([x / 4, y / 4, 31, x / 4 + y / 4]);
            }
        }
        let mut packed = Vec::new();
        assert_eq!(plane(&mut packed, &rgba, 64).unwrap(), [0, 16]);
        for (i, p) in rgba.chunks_exact(4).enumerate() {
            assert_eq!(&packed[i / 256 * 16 + i % 64 / 4].to_le_bytes(), p);
        }
        *rgba.last_mut().unwrap() ^= 1;
        assert_eq!(plane(&mut packed, &rgba, 64).unwrap(), [256, 64]);
    }

    #[test]
    fn use_shared_material_encoding_and_fallback() {
        let mut t = TileSet::placeholder(2);
        t.surfaces.push(Surface {
            map: [12, 32, 255, 108].repeat(256),
            emission: 64,
            normals: vec![255; 4],
            texel: 1,
            blocks: 1,
            ..Default::default()
        });
        let packed = build(&t, &[]).unwrap();
        assert_eq!(&packed[..4], &[16, 16, 272, 528]);
        assert_eq!(&packed[8..12], &[784, 16, 0, 0]);
        assert_eq!(packed[272].to_le_bytes(), [243, 32, 64, 108]);
        assert_eq!(packed[528].to_le_bytes(), [128, 128, 0, 255]);
        t.surfaces[0].map.truncate(8);
        assert_eq!(&build(&t, &[]).unwrap()[..4], &[16, 16, 0, 0]);
    }
    #[test]
    fn identical_colors_do_not_alias_distinct_surfaces() {
        let mut t = TileSet::placeholder(2);
        t.layers[1] = t.layers[0].clone();
        t.surfaces = vec![
            Surface {
                map: vec![33; 1024],
                texel: 1,
                blocks: 1,
                ..Default::default()
            };
            2
        ];
        let same = build(&t, &[]).unwrap();
        assert_eq!(&same[..8], &same[8..16]);
        t.surfaces[1].map[0] = 222;
        let different = build(&t, &[]).unwrap();
        assert_eq!(different[0], different[8]);
        assert_ne!(different[2], different[10]);
    }
}
