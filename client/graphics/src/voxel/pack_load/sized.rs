//! 读包目录。按精度档另画过的贴图放在`<包>/sizes/<边长>/textures/{block,item}`，盖在包自己的同名贴图上。
//! 只有缩放得不到的画（像素画）需要它；没有这个目录的包由原图缩放出各档。
use super::{pngs_named, take_surfaces, Pack};
use mw_scene::voxel::resource::{parse_blocks, parse_manifest};
use std::collections::BTreeMap;
use std::{fs, path::Path};

/// Reads one pack directory. The manifest is required. Without a block table it is a layer
/// that replaces textures only.
pub fn load_dir(dir: &Path) -> Result<Pack, String> {
    let text = |f: &str| {
        fs::read_to_string(dir.join(f)).map_err(|e| format!("{}/{f}：{e}", dir.display()))
    };
    // Block textures by plain name, item icons as `item/<name>`.
    let mut textures = pngs_named(&dir.join("textures/block"), "");
    textures.extend(pngs_named(&dir.join("textures/item"), "item/"));
    let mut surfaces = take_surfaces(&mut textures);
    let (normals, masks) = super::super::materials::channels::extract(&mut textures, &mut surfaces);
    Ok(Pack {
        manifest: parse_manifest(&text("pack.json")?)?,
        blocks: if dir.join("blocks.json").is_file() {
            parse_blocks(&mw_pack_index::blocks_json(dir).map_err(|e| format!("{e}"))?)?
        } else {
            BTreeMap::new()
        },
        textures,
        surfaces,
        normals,
        masks,
        colormaps: pngs_named(&dir.join("colormaps"), ""),
    })
}

/// 读一个包，再盖上它为 `size` 这一档另画的贴图。
pub fn load_sized(dir: &Path, size: u32) -> Result<Pack, String> {
    let mut pack = load_dir(dir)?;
    let drawn = dir.join(format!("sizes/{size}/textures"));
    let mut textures = pngs_named(&drawn.join("block"), "");
    textures.extend(pngs_named(&drawn.join("item"), "item/"));
    let mut surfaces = take_surfaces(&mut textures);
    let (normals, masks) = super::super::materials::channels::extract(&mut textures, &mut surfaces);
    pack.normals.retain(|name, _| !textures.contains_key(name));
    pack.normals.extend(normals);
    pack.masks.retain(|name| !textures.contains_key(name));
    pack.masks.extend(masks);
    // 换了颜色图就不再配原来的材质图。
    pack.surfaces.retain(|name, _| !textures.contains_key(name));
    pack.surfaces.extend(surfaces);
    pack.textures.extend(textures);
    Ok(pack)
}
