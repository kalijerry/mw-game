//! 细分方块材质识别：在不改动 8 元 `Surface` 枚举的前提下，
//! 独立区分冰/浮冰/蓝冰/脆冰、紫晶与铜块的脚步/挖掘/破坏/放置音色。

/// 需要独立音色细分的方块材质键名列表。
pub const FINE_SURFACES: [&str; 6] = [
    "ice",
    "packed_ice",
    "blue_ice",
    "frosted_ice",
    "amethyst",
    "copper",
];

/// 判断方块注册名是否命中细分材质，返回稳定材质键名。
///
/// 按 `_` 分词匹配，避免 `"sandstone"`、`"copper_ore"` 或 `"device"` 误判。
pub fn fine_surface_key(block_name: &str) -> Option<&'static str> {
    let n = block_name.rsplit(':').next().unwrap_or(block_name);
    let has = |word: &str| n.split('_').any(|tok| tok == word);
    if (has("blue") && has("ice")) || n == "blue_ice" {
        return Some("blue_ice");
    }
    if ((has("pack") || has("packed")) && has("ice")) || n == "pack_ice" || n == "packed_ice" {
        return Some("packed_ice");
    }
    if (has("frosted") && has("ice")) || n == "frosted_ice" {
        return Some("frosted_ice");
    }
    if has("ice") && !has("device") && !has("slice") && !has("service") {
        return Some("ice");
    }
    if has("amethyst") {
        return Some("amethyst");
    }
    if has("copper")
        && (has("block") || has("cut") || has("slab") || has("stairs") || has("pillar"))
        && !has("ore")
    {
        return Some("copper");
    }
    None
}

/// 细分材质在资源包缺失时的内置回退通道材质键。
pub fn fine_surface_fallback_key(mat: &str) -> &'static str {
    match mat {
        "copper" => "metal",
        _ => "glass",
    }
}

/// 细分材质的中文名。
pub fn fine_surface_name_zh(mat: &str) -> &'static str {
    match mat {
        "ice" => "冰",
        "packed_ice" => "浮冰",
        "blue_ice" => "蓝冰",
        "frosted_ice" => "脆冰",
        "amethyst" => "紫晶",
        "copper" => "铜块",
        _ => "石头",
    }
}
