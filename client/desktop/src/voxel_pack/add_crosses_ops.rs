//! 从 `voxel_pack` 拆出：`add_crosses`、`tiles_at`、`crack_textures` 等。

use super::*;

/// 花草按贴图的不透明范围定点选盒。
pub(super) fn add_crosses(
    models: &mut Models,
    blocks: &str,
    stack: &pack_load::PackStack,
) -> Result<(), String> {
    models.add_crosses(blocks, &|name| {
        let image = stack.texture(name)?.first_frame();
        cross_bounds(&image.px, image.width)
    })
}

/// 给方块表里每个贴图槽一层材质，模型贴图按名称各占一层。`size` 是精度，只要颜色的地方用小的。
/// 找不到材质包时用纯色占位，游戏照常可玩。
pub fn tiles_at(
    size: Option<u32>,
    blocks: &[(String, [u16; 6])],
    named: &[(u16, String)],
) -> (TileSet, Vec<String>) {
    match load_stack_at(size) {
        Ok(stack) => {
            let (mut set, mut log) = stack.build_tiles_named(blocks, named, (0.6, 0.5));
            if named.iter().any(|(_, n)| n.starts_with("player_pack/")) {
                let pack_images = crate::fitting::player_pack_images(named);
                for (slot, name) in named {
                    let Some(rest) = name.strip_prefix("player_pack/") else {
                        continue;
                    };
                    let idx = usize::from(*slot);
                    if idx == 0 || idx >= set.layers.len() {
                        continue;
                    }
                    let img = pack_images.get(slot).cloned().or_else(|| {
                        let (_, tex) = rest.split_once('/')?;
                        stack
                            .texture(&format!("item/player_smith_{tex}"))
                            .map(compose::Image::first_frame)
                    });
                    if let Some(img) = img {
                        set.layers[idx] = img.resized(set.size).px;
                        set.surfaces[idx] = Default::default();
                    }
                }
                log.retain(|line| !line.contains("player_pack/"));
            }
            // 槽位 0 留给缺失贴图。编号超出一页的面也落在这里，不能被它们的贴图占掉。
            if let Some(first) = set.layers.first_mut() {
                *first = compose::missing(set.size).px;
            }
            if let Some(first) = set.surfaces.first_mut() {
                *first = Default::default();
            }
            (set, log)
        }
        Err(e) => {
            let count = blocks
                .iter()
                .flat_map(|b| b.1)
                .chain(named.iter().map(|n| n.0))
                .max()
                .map_or(1, |m| m as usize + 1);
            (
                TileSet::placeholder(count),
                vec![format!("材质包不可用，用占位色：{e}")],
            )
        }
    }
}

/// 读取 10 阶段方块破坏裂纹贴图（`break_stage_0`..`break_stage_9`），统一为相同正方形尺寸。
/// 缺失任意阶段或材质包不可用时返回 `None`，由渲染器改用内置退路。
pub fn crack_textures() -> Option<(u32, Vec<Vec<u8>>)> {
    let stack = load_stack().ok()?;
    let mut images = Vec::with_capacity(mw_scene::scene::crack::CRACK_STAGES);
    for stage in 0..mw_scene::scene::crack::CRACK_STAGES {
        let img = stack
            .texture(&format!("break_stage_{stage}"))?
            .first_frame();
        images.push(img);
    }
    let size = images
        .iter()
        .map(|i| i.width.max(i.height))
        .max()
        .unwrap_or(16);
    let layers = images
        .into_iter()
        .map(|i| {
            if i.width == size && i.height == size {
                i.px
            } else {
                i.resized(size).px
            }
        })
        .collect();
    Some((size, layers))
}

/// 读取洁净室漏风处高亮贴图（`cleanroom_breach_highlight`）。缺失或材质包不可用时返回 `None`。
pub fn breach_texture() -> Option<(u32, Vec<u8>)> {
    let stack = load_stack().ok()?;
    let img = stack.texture("cleanroom_breach_highlight")?.first_frame();
    let size = img.width.max(img.height);
    if size == 0 {
        return None;
    }
    let px = if img.width == size && img.height == size {
        img.px
    } else {
        img.resized(size).px
    };
    Some((size, px))
}
