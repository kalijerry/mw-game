//! 物品图标 1→2→3→4→5 缺图回退顺序与 `compose.json` 合成缓存测试。

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mw_uipaint::{IconOrigin, PackIcons};
mod compose_derives_exact_ramp_caches_results_and_supports_layers_ops;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-icons-fb-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_png(path: &Path, side: u32, rgba: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, side, side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(rgba).unwrap();
    writer.finish().unwrap();
    fs::write(path, out).unwrap();
}

fn solid(rgba: [u8; 4]) -> Vec<u8> {
    rgba.repeat(4)
}

fn write_compose_pack(dir: &Path, base_hex: &str, template_r: u8) {
    fs::create_dir_all(dir.join("templates")).unwrap();
    write_png(
        &dir.join("templates/ingot.png"),
        2,
        &[
            template_r, 0, 0, 255, template_r, 0, 0, 0, 0, 0, 0, 255, 4, 0, 0, 255,
        ],
    );
    fs::write(
        dir.join("materials.json"),
        format!(
            r##"{{"groups":{{"metal":["copper","tin"]}},"materials":{{"copper":{{"color":"{base_hex}"}},"tin":{{"ramp":["#112233","#223344","#334455","#445566","#556677"]}}}}}}"##
        ),
    )
    .unwrap();
    fs::write(
        dir.join("compose.json"),
        r#"{"version":1,"families":{
            "ingot":{"kind":"item","name":"ingot_{material}","group":"metal","layers":[{"template":"ingot"}]},
            "ore":{"kind":"block","name":"ore_{material}","group":"metal","layers":[{"template":"ingot"}]}
        }}"#,
    )
    .unwrap();
}

#[test]
fn five_step_fallback_order_resolves_strictly_in_sequence() {
    let player = temp_dir("player");
    let default = temp_dir("default");
    write_compose_pack(&player, "#b8683c", 2);

    let png_px = solid([10, 20, 30, 255]);
    let block_px = solid([40, 50, 60, 255]);
    let default_px = solid([70, 80, 90, 255]);

    // 1: 同名 PNG 同时存在时优先于组合、小方块和默认包
    write_png(&player.join("textures/item/ingot_copper.png"), 2, &png_px);
    // 4: 默认包里也有同名 PNG
    write_png(
        &default.join("textures/item/ingot_copper.png"),
        2,
        &default_px,
    );
    write_png(&default.join("textures/item/ingot_tin.png"), 2, &default_px);
    write_png(
        &default.join("textures/item/stone_block.png"),
        2,
        &default_px,
    );
    write_png(
        &default.join("textures/item/only_default.png"),
        2,
        &default_px,
    );

    let (items, _) = mw_sandbox::builtin().unwrap();
    let ctx = egui::Context::default();
    let mut icons = PackIcons::load(&ctx, std::slice::from_ref(&player), &items)
        .with_default_pack(&default)
        .with_error_texture();
    let b = block_px.clone();
    icons.fill(move |key| {
        (key == "stone_block" || key == "ingot_copper" || key == "ingot_tin")
            .then(|| (2, b.clone()))
    });

    // 步骤 1：玩家包同名 PNG
    assert_eq!(
        icons.resolve("item/ingot_copper"),
        (IconOrigin::PackPng, (2, png_px))
    );
    // 步骤 2：玩家包 compose.json 合成（覆盖步骤 3 小方块与步骤 4 默认包）
    let (origin, (side, px)) = icons.resolve("item/ingot_tin");
    assert_eq!((origin, side), (IconOrigin::Composed, 2));
    assert_eq!(&px[0..4], &[0x33, 0x44, 0x55, 255], "显式 ramp[2] 命中");
    assert_eq!(&px[4..8], &[0, 0, 0, 0], "alpha=0 保持透明");
    assert_eq!(&px[8..12], &[0x11, 0x22, 0x33, 255], "ramp[0]");
    assert_eq!(&px[12..16], &[0x55, 0x66, 0x77, 255], "ramp[4]");
    // kind="block" 的族不得在物品图标步骤 2 命中
    assert_eq!(icons.resolve("item/ore_copper").0, IconOrigin::Error);
    // 步骤 3：同名方块等距小方块（覆盖步骤 4 默认包）
    assert_eq!(
        icons.resolve("item/stone_block"),
        (IconOrigin::BlockIcon, (2, block_px))
    );
    // 步骤 4：玩家包缺图落到内置默认包
    assert_eq!(
        icons.resolve("item/only_default"),
        (IconOrigin::DefaultPack, (2, default_px))
    );
    // 步骤 5：全部缺失返回洋红/黑错误棋盘格
    let (err_origin, err_px) = icons.resolve("item/does_not_exist");
    assert_eq!(err_origin, IconOrigin::Error);
    assert_eq!(err_px, PackIcons::error_icon(16));
    assert_eq!(&err_px.1[0..4], &[255, 0, 255, 255]);
    assert_eq!(&err_px.1[32..36], &[0, 0, 0, 255]);

    let _ = fs::remove_dir_all(&player);
    let _ = fs::remove_dir_all(&default);
}

#[test]
fn player_pack_missing_or_broken_png_falls_back_to_default_pack_and_error() {
    let player = temp_dir("player-broken");
    let default = temp_dir("default-clean");
    let (items, _) = mw_sandbox::builtin().unwrap();
    let mut ids = items.ids();
    let (missing_in_player, broken_in_player, missing_everywhere) = (
        ids.next().unwrap(),
        ids.next().unwrap(),
        ids.next().unwrap(),
    );
    let name = |id| items.get(id).icon_name().to_owned();
    let good = solid([12, 34, 56, 255]);

    write_png(
        &default
            .join("textures/item")
            .join(format!("{}.png", name(missing_in_player))),
        2,
        &good,
    );
    write_png(
        &default
            .join("textures/item")
            .join(format!("{}.png", name(broken_in_player))),
        2,
        &good,
    );
    fs::create_dir_all(player.join("textures/item")).unwrap();
    fs::write(
        player
            .join("textures/item")
            .join(format!("{}.png", name(broken_in_player))),
        b"corrupt",
    )
    .unwrap();

    let ctx = egui::Context::default();
    let icons = PackIcons::load(&ctx, std::slice::from_ref(&player), &items)
        .with_default_pack(&default)
        .with_error_texture();

    assert_eq!(
        icons.origin(missing_in_player),
        Some(IconOrigin::DefaultPack)
    );
    assert_eq!(
        icons.origin(broken_in_player),
        Some(IconOrigin::DefaultPack)
    );
    assert_eq!(icons.origin(missing_everywhere), Some(IconOrigin::Error));
    assert!(icons.has(missing_everywhere));
    assert_eq!(icons.take_problems().len(), 1);

    let _ = fs::remove_dir_all(&player);
    let _ = fs::remove_dir_all(&default);
}
