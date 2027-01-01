//! 让整套随包玻璃排在扩展介质之后，从玻璃下方只拍它投在白地上的颜色。
use super::*;
use mw_graphics::voxel::pack_load::{load_dir, PackStack};
use std::path::Path;

const COLORS: [&str; 16] = [
    "white",
    "black",
    "red",
    "orange",
    "yellow",
    "green",
    "blue",
    "purple",
    "light_gray",
    "gray",
    "brown",
    "lime",
    "cyan",
    "light_blue",
    "magenta",
    "pink",
];
const KINDS: [&str; 4] = ["glass", "sheet_glass", "glass_pane", "sheet_glass_pane"];
const FIRST: u16 = 260;

/// 先占用 256 种不同透明介质，检查整块、窗格和两种无缝形式的实际贴图。
fn palette() -> (TileSet, Vec<(String, u16)>) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");
    let pack = PackStack::new(vec![load_dir(&dir).expect("默认包")]).with_size(16);
    let names = COLORS
        .into_iter()
        .flat_map(|color| KINDS.map(|kind| format!("base:{kind}_{color}")))
        .chain(
            ["glass", "tinted_glass", "glass_pigmented", "ice"].map(|kind| format!("base:{kind}")),
        );
    let blocks: Vec<_> = names
        .zip(FIRST..)
        .map(|(name, tile)| (name, [tile; 6]))
        .collect();
    let (mut set, warnings) = pack.build_tiles(&blocks, (0.6, 0.5));
    assert!(warnings.is_empty(), "{warnings:?}");
    for pixel in set.layers[3].chunks_exact_mut(4) {
        pixel.copy_from_slice(&[176, 176, 176, 255]);
    }
    for (value, surface) in (0..=255).zip(&mut set.surfaces[4..FIRST as usize]) {
        surface.inside = Some(Inside {
            tint: [value, 42, 240],
            cloudy: value,
        });
    }
    let cases: Vec<_> = blocks
        .into_iter()
        .map(|(name, slots)| (name, slots[0]))
        .collect();
    let mut distinct = std::collections::HashSet::new();
    for group in cases[..COLORS.len() * 4].chunks_exact(4) {
        let medium = set.surfaces[group[0].1 as usize].inside.expect("彩玻璃");
        assert_eq!(medium.cloudy, 0);
        assert!(distinct.insert(medium), "{group:?}");
        for (name, tile) in group {
            assert_eq!(set.surfaces[*tile as usize].inside, Some(medium), "{name}");
        }
    }
    // 为每层配一块同纹理、同边框的无色对照。直接用裸地会把边框投下的阴影也算进吸收。
    for (_, tile) in &cases {
        let i = usize::from(*tile);
        set.layers.push(set.layers[i].clone());
        let mut neutral = set.surfaces[i].clone();
        neutral.inside = Some(Inside {
            tint: [255; 3],
            cloudy: 0,
        });
        set.surfaces.push(neutral);
    }
    (set, cases)
}

fn through(r: &mut Renderer, revision: u64, tile: u16) -> [f32; 3] {
    let mut scene = world(revision, true);
    for v in &mut scene.translucent.vertices {
        v.tile = tile;
    }
    shot(r, &format!("shade-{tile}"), &scene)
}

#[test]
fn every_glass_colour_filters_sunlight_after_256_other_media() {
    let (set, cases) = palette();
    let Ok(mut r) = Renderer::offscreen([120, 80], false) else {
        return;
    };
    r.enable_voxels(&set, &ShaderPack::builtin_top())
        .expect("彩玻璃");
    assert_eq!(
        r.voxels().unwrap().0.tier(),
        mw_graphics::voxel::pack::Tier::Top
    );
    r.time_of_day = 0.5;
    let controls = u16::try_from(cases.len()).unwrap();
    for (name, tile) in cases {
        let tint = set.surfaces[usize::from(tile)].inside.expect("透射色").tint;
        let rev = 2 * u64::from(tile);
        let under = through(&mut r, rev, tile);
        let neutral = through(&mut r, rev + 1, tile + controls);
        let loss: [f32; 3] = std::array::from_fn(|i| neutral[i] - under[i]);
        println!("{name} {tint:?} {under:?} {neutral:?}");
        assert!(loss.iter().any(|&x| x > 1.), "缺少染色 {name} {loss:?}");
        // 中性色只看衰减。染料两通道差距明显时，检查透得多的通道损失更少。
        for i in 0..3 {
            for j in 0..3 {
                if tint[i].saturating_sub(tint[j]) > 48 {
                    assert!(loss[j] > loss[i] + 2., "透射通道错误 {name} {loss:?}");
                }
            }
        }
    }
}
