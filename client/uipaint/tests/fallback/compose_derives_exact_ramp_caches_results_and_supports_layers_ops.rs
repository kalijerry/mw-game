//! 从 `fallback` 拆出：`compose_derives_exact_ramp_caches_results_and_supports_layers`、`broken_compose_json_logs_once_and_falls_through`、`default_pack_composes_dust_copper_without_png`。

use super::*;

#[test]
fn compose_derives_exact_ramp_caches_results_and_supports_layers() {
    let dir = temp_dir("compose-cache");
    fs::create_dir_all(dir.join("templates")).unwrap();
    fs::create_dir_all(dir.join("textures/base")).unwrap();
    write_png(
        &dir.join("textures/base/bg.png"),
        2,
        &solid([100, 100, 100, 255]),
    );
    write_png(
        &dir.join("templates/badge.png"),
        2,
        &[0, 0, 0, 255, 1, 0, 0, 255, 3, 0, 0, 255, 0, 0, 0, 0],
    );
    fs::write(
        dir.join("materials.json"),
        r##"{"groups":{"metal":["copper","iron","invalid"],"other":[]},"materials":{"copper":{"color":"#b8683c"},"iron":{"color":"#8c7468"},"invalid":{"color":"#a中bc"}}}"##,
    )
    .unwrap();
    fs::write(
        dir.join("compose.json"),
        r#"{"version":1,"families":{"layered":{"kind":"item","name":"layered_{material}","group":"metal","layers":[{"texture":"base/bg"},{"template":"badge","ramp":"material"}]}}}"#,
    )
    .unwrap();

    let (items, _) = mw_sandbox::builtin().unwrap();
    let ctx = egui::Context::default();
    let icons = PackIcons::load(&ctx, std::slice::from_ref(&dir), &items);
    assert_eq!(icons.resolve("layered_invalid").0, IconOrigin::Error);
    let first = icons.resolve("layered_copper");
    assert_eq!(first.0, IconOrigin::Composed);
    // 验证整数混合公式：(a*(100-w) + b*w + 50) / 100
    let mix = |a: u8, b: u8, w: u32| ((a as u32 * (100 - w) + b as u32 * w + 50) / 100) as u8;
    let base = [0xB8u8, 0x68, 0x3C];
    let t0 = [
        mix(base[0], 0x10, 72),
        mix(base[1], 0x14, 72),
        mix(base[2], 0x1E, 72),
        255,
    ];
    let t1 = [
        mix(base[0], 0x1C, 45),
        mix(base[1], 0x25, 45),
        mix(base[2], 0x40, 45),
        255,
    ];
    let t3 = [
        mix(base[0], 0xFF, 30),
        mix(base[1], 0xE6, 30),
        mix(base[2], 0xB4, 30),
        255,
    ];
    assert_eq!(&first.1 .1[0..4], &t0);
    assert_eq!(&first.1 .1[4..8], &t1);
    assert_eq!(&first.1 .1[8..12], &t3);
    assert_eq!(&first.1 .1[12..16], &[100, 100, 100, 255], "透明处保留底图");

    // 删除模板与底图后再次解析，必须命中缓存
    fs::remove_dir_all(dir.join("templates")).unwrap();
    fs::remove_dir_all(dir.join("textures")).unwrap();
    assert_eq!(icons.resolve("layered_copper"), first);
    // 不在 group 里的材料不得匹配
    assert_eq!(icons.resolve("layered_gold").0, IconOrigin::Error);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn broken_compose_json_logs_once_and_falls_through() {
    let dir = temp_dir("broken-compose");
    fs::write(dir.join("compose.json"), "{").unwrap();
    fs::write(dir.join("materials.json"), "{}").unwrap();
    let (items, _) = mw_sandbox::builtin().unwrap();
    let ctx = egui::Context::default();
    let mut icons = PackIcons::load(&ctx, std::slice::from_ref(&dir), &items).with_error_texture();
    let calls = Rc::new(Cell::new(0));
    let counted = calls.clone();
    icons.fill(move |key| {
        counted.set(counted.get() + 1);
        (key == "fallback_block").then(|| (2, solid([9, 9, 9, 255])))
    });
    assert_eq!(icons.resolve("fallback_block").0, IconOrigin::BlockIcon);
    assert_eq!(icons.resolve("still_missing").0, IconOrigin::Error);
    assert_eq!(calls.get(), 2);
    assert_eq!(
        icons.take_problems().len(),
        1,
        "损坏的 compose.json 只报告一次"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn default_pack_composes_dust_copper_without_png() {
    let default = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default");
    assert!(!default.join("textures/item/dust_copper.png").is_file());
    let (items, _) = mw_sandbox::builtin().unwrap();
    let ctx = egui::Context::default();
    let icons = PackIcons::load(&ctx, &[default], &items);
    let (origin, (side, px)) = icons.resolve("item/dust_copper");
    assert_eq!(origin, IconOrigin::Composed);
    assert!(side >= 16 && px.len() == side * side * 4);
    assert!(px.chunks_exact(4).any(|p| p[3] > 0));
    assert!(icons.take_problems().is_empty());
}
