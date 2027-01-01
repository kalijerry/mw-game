//! 同包、同精度的分图覆盖合图对应通道。缩放与动画截帧沿用颜色图的规则。
use super::super::{
    compose::Image,
    pack_load::PackStack,
    surface::{Surface, FINE_ART},
};
use mw_scene::voxel::{glow::Glow, resource::FaceLook};
use std::collections::{BTreeSet, HashMap};

const PLAIN: [u8; 4] = [26, 0, 0, 255];
const SUFFIXES: [&str; 5] = ["_roughness", "_metallic", "_emissive", "_height", "_normal"];
type Images = HashMap<String, Image>;

pub(in crate::voxel) fn extract(
    tiles: &mut Images,
    maps: &mut Images,
) -> (Images, BTreeSet<String>) {
    let mut normals = Images::new();
    let mut masks = BTreeSet::new();
    let mut names: Vec<_> = tiles
        .keys()
        .filter_map(|n| {
            let (i, tile) = SUFFIXES
                .iter()
                .enumerate()
                .find_map(|(i, s)| Some((i, n.strip_suffix(s)?)))?;
            tiles
                .contains_key(tile)
                .then(|| (n.clone(), tile.to_owned(), i))
        })
        .collect();
    // 名字嵌套时优先解析最长的后缀链，避免受散列表遍历次序影响。
    names.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    for (name, tile, channel) in names {
        let (Some(src), Some(color)) = (tiles.remove(&name), tiles.get(&tile)) else {
            continue;
        };
        let (width, height) = (color.width, color.height);
        if (src.width, src.height) != (width, height) {
            eprintln!("材质包：{name} 与颜色贴图尺寸不同，不使用");
            continue;
        }
        let map = maps.entry(tile.clone()).or_insert_with(|| Image {
            width,
            height,
            px: PLAIN.repeat(color.px.len() / 4),
        });
        if channel == 4 {
            normals.insert(tile, src);
            continue;
        }
        if channel == 2 {
            masks.insert(tile);
        }
        for (out, p) in map.px.chunks_exact_mut(4).zip(src.px.chunks_exact(4)) {
            out[channel] = match channel {
                0 => 255 - p[0],  // 合图存光滑度
                3 => p[0].max(1), // 零高度保留给无图层
                _ => p[0],
            };
        }
    }
    (normals, masks)
}

// 只在明确的材质组中估算局部金属。贴图有显式材质时以作者标注为准。
pub(super) fn family(name: &str) -> u8 {
    let mut words = name.split(['_', '/', '-']);
    if words
        .clone()
        .any(|w| matches!(w, "snow" | "ice" | "crystal" | "frost" | "quartz"))
    {
        return 2;
    }
    if words.clone().any(|w| {
        matches!(
            w,
            "leather" | "wood" | "wooden" | "stone" | "cloth" | "bone" | "flint"
        )
    }) {
        return 0;
    }
    if words
        .clone()
        .any(|w| matches!(w, "gold" | "bronze" | "copper" | "brass"))
    {
        return 3;
    }
    u8::from(words.any(|w| {
        matches!(
            w,
            "iron"
                | "steel"
                | "metal"
                | "silver"
                | "tin"
                | "aluminum"
                | "titanium"
                | "blade"
                | "rail"
                | "axe"
                | "pickaxe"
                | "shovel"
                | "sword"
                | "hoe"
                | "wrench"
                | "hammer"
                | "armor"
                | "saw"
                | "shears"
        )
    }))
}

pub(in crate::voxel) fn assemble(
    pack: &PackStack,
    look: &FaceLook,
    size: u32,
    blocks: u32,
    mut glow: Glow,
) -> Surface {
    let resize = |i: &Image| i.first_frame().resized(size).px;
    let base = &look.texture;
    let overlay = look
        .overlay
        .as_deref()
        .and_then(|n| Some((n, pack.texture(n)?)));
    let (normal, mask) = pack.normal_and_mask(base);
    let (above, extra) = overlay.map_or((None, false), |(n, _)| pack.normal_and_mask(n));
    if (mask || extra) && glow.emission <= 0. {
        glow.emission = 1.;
    }
    let cover = overlay.map(|(_, image)| resize(image));
    let merge = |base: Option<&Image>, top: Option<&Image>, fill: [u8; 4]| {
        if base.is_none() && top.is_none() {
            return None;
        }
        let plain = || fill.repeat((size * size) as usize);
        let mut out = base.map(resize).unwrap_or_else(plain);
        if let Some(alpha) = &cover {
            let src = top.map(resize).unwrap_or_else(plain);
            for ((d, s), c) in out
                .chunks_exact_mut(4)
                .zip(src.chunks_exact(4))
                .zip(alpha.chunks_exact(4))
            {
                if c[3] >= 128 {
                    d.copy_from_slice(s);
                }
            }
        }
        Some(out)
    };
    let map = merge(
        pack.surface(base),
        overlay.and_then(|(n, _)| pack.surface(n)),
        PLAIN,
    );
    let drawn = pack.texture(base).map_or(size, |t| t.width);
    let mut surface = Surface::new(map, size / drawn.max(1), blocks, glow);
    surface.fine = !surface.map.is_empty() && drawn >= FINE_ART * blocks;
    surface.normals = merge(normal, above, [0; 4]).unwrap_or_default();
    surface.family = family(base);
    surface
}
