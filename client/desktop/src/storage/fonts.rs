//! 字体加载：优先级为 `MW_FONT` > 材质包 `font/*.ttf|*.otf` > 内置与系统中文字体回退。

use mw_uipaint::SEMIBOLD_FONT_FAMILY;
use std::sync::Arc;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// 判断字节流是否具有常见的 TrueType / OpenType / TTC 文件头，避免坏字体触发排版 panic。
pub(crate) fn is_valid_sfnt(bytes: &[u8]) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    matches!(
        &bytes[..4],
        [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" | b"typ1" | b"ttcf"
    )
}

/// 按材质包叠层顺序（高优先级在前）枚举 `font/` 下的 `.ttf` / `.otf` 字体文件。
pub(crate) fn pack_font_candidates(stack_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in stack_dirs.iter().rev() {
        let Ok(entries) = fs::read_dir(dir.join("font")) else {
            continue;
        };
        let mut local: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("otf")
                    })
            })
            .collect();
        local.sort();
        out.extend(local);
    }
    out
}

fn read_valid_font(path: &Path, label: &str) -> Option<Vec<u8>> {
    let bytes = fs::read(path).ok()?;
    if is_valid_sfnt(&bytes) {
        Some(bytes)
    } else {
        eprintln!("跳过无效字体（{label}）：{}", path.display());
        None
    }
}

fn system_cjk_candidates() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = [env::current_dir().ok(), env::current_exe().ok()]
        .into_iter()
        .flatten()
        .flat_map(|start| {
            start
                .ancestors()
                .map(|d| d.join("assets/fonts/cjk.ttf"))
                .collect::<Vec<_>>()
        })
        .collect();
    if let Some(root) = env::var_os("WINDIR") {
        let dir = PathBuf::from(root).join("Fonts");
        paths.extend(
            [
                "msyh.ttc",
                "msyh.ttf",
                "simhei.ttf",
                "simsun.ttc",
                "msjh.ttc",
                "YuGothM.ttc",
            ]
            .map(|f| dir.join(f)),
        );
    }
    let dir = PathBuf::from("/System/Library/Fonts");
    paths.extend(
        [
            "PingFang.ttc",
            "STHeiti Light.ttc",
            "Hiragino Sans GB.ttc",
            "STHeiti Medium.ttc",
        ]
        .map(|f| dir.join(f)),
    );
    paths.extend(
        [
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansSC-Regular.otf",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
            "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        ]
        .map(PathBuf::from),
    );
    paths
}

/// 加载字体到 `ctx`：`MW_FONT` 优先，其次材质包自定义字体，末尾保留中文字体回退。
///
/// 同步注册 `Proportional`（正文）、`semibold`（中粗标题/按钮）与 `Monospace`（等宽数字优先，
/// 末尾挂中文字体回退，确保数字 `0–9` 严格等宽不抖动）。
pub(crate) fn load_fonts_with_sources(
    ctx: &egui::Context,
    mw_font: Option<PathBuf>,
    pack_dirs: &[PathBuf],
) {
    let override_bytes = mw_font.and_then(|p| read_valid_font(&p, "MW_FONT"));
    let pack_bytes = pack_font_candidates(pack_dirs)
        .into_iter()
        .find_map(|p| read_valid_font(&p, "材质包"));
    let cjk_bytes = system_cjk_candidates()
        .into_iter()
        .find_map(|p| fs::read(p).ok());
    let mut fonts = egui::FontDefinitions::default();
    let semibold_family = egui::FontFamily::Name(Arc::from(SEMIBOLD_FONT_FAMILY));
    let mut semibold = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some(bytes) = cjk_bytes {
        fonts
            .font_data
            .insert("cjk".to_owned(), egui::FontData::from_owned(bytes).into());
        for family in fonts.families.values_mut() {
            family.push("cjk".to_owned());
        }
        semibold.push("cjk".to_owned());
    } else if override_bytes.is_none() && pack_bytes.is_none() {
        eprintln!("找不到中文字体：assets/fonts/cjk.ttf 缺失，可用 MW_FONT 指定字体文件。");
    }
    if let Some(bytes) = pack_bytes {
        fonts
            .font_data
            .insert("pack".to_owned(), egui::FontData::from_owned(bytes).into());
        if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            prop.insert(0, "pack".to_owned());
        }
        semibold.insert(0, "pack".to_owned());
    }
    if let Some(bytes) = override_bytes {
        fonts.font_data.insert(
            "mw_font".to_owned(),
            egui::FontData::from_owned(bytes).into(),
        );
        if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            prop.insert(0, "mw_font".to_owned());
        }
        semibold.insert(0, "mw_font".to_owned());
    }
    fonts.families.insert(semibold_family, semibold);
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_pack(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("mw-font-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(dir.join("font")).unwrap();
        dir
    }

    #[test]
    fn candidates_prefer_top_pack_and_sort_deterministically() {
        let low = temp_pack("low");
        let high = temp_pack("high");
        fs::write(low.join("font/b.ttf"), b"x").unwrap();
        fs::write(low.join("font/a.otf"), b"x").unwrap();
        fs::write(low.join("font/ignore.png"), b"x").unwrap();
        fs::write(high.join("font/top.TTF"), b"x").unwrap();
        let list = pack_font_candidates(&[low.clone(), high.clone()]);
        assert_eq!(
            list,
            vec![
                high.join("font/top.TTF"),
                low.join("font/a.otf"),
                low.join("font/b.ttf"),
            ]
        );
        let _ = fs::remove_dir_all(&low);
        let _ = fs::remove_dir_all(&high);
    }

    #[test]
    fn pack_font_and_env_override_keep_cjk_fallback() {
        let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/cjk.ttf");
        let font_bytes = fs::read(&bundled).expect("bundled cjk.ttf");
        let pack = temp_pack("valid");
        fs::write(pack.join("font/custom.ttf"), &font_bytes).unwrap();
        let ctx = egui::Context::default();
        load_fonts_with_sources(&ctx, None, std::slice::from_ref(&pack));
        let _ = ctx.run_ui(Default::default(), |root| {
            let galley = root.ctx().fonts_mut(|f| {
                f.layout_no_wrap(
                    "材质包字体 测试".into(),
                    egui::FontId::proportional(20.),
                    egui::Color32::WHITE,
                )
            });
            assert!(galley.size().x > 80.0);
        });
        let env_ctx = egui::Context::default();
        load_fonts_with_sources(&env_ctx, Some(bundled), std::slice::from_ref(&pack));
        let _ = env_ctx.run_ui(Default::default(), |root| {
            let galley = root.ctx().fonts_mut(|f| {
                f.layout_no_wrap(
                    "覆盖字体 测试".into(),
                    egui::FontId::proportional(20.),
                    egui::Color32::WHITE,
                )
            });
            assert!(galley.size().x > 80.0);
        });
        let _ = fs::remove_dir_all(&pack);
    }

    #[test]
    fn invalid_pack_font_is_skipped_without_panicking() {
        let bad = temp_pack("bad");
        fs::write(bad.join("font/broken.ttf"), b"not a font file").unwrap();
        assert!(!is_valid_sfnt(b"not a font file"));
        let ctx = egui::Context::default();
        load_fonts_with_sources(&ctx, None, std::slice::from_ref(&bad));
        let _ = ctx.run_ui(Default::default(), |root| {
            let galley = root.ctx().fonts_mut(|f| {
                f.layout_no_wrap(
                    "新建世界".into(),
                    egui::FontId::proportional(20.),
                    egui::Color32::WHITE,
                )
            });
            assert!(galley.size().x > 40.0);
        });
        let _ = fs::remove_dir_all(&bad);
    }

    #[test]
    fn registers_semibold_and_keeps_mono_numeric_digits_equal_width() {
        let ctx = egui::Context::default();
        load_fonts_with_sources(&ctx, None, &[]);
        let measure = mw_uipaint::EguiTextMeasure::new(ctx.clone());
        use mw_ui::draw::FontStyle;
        use mw_ui::measure::TextMeasure;
        let _ = ctx.run_ui(Default::default(), |_| {
            let w_reg = measure.width("工业面板", FontStyle::Regular, 13.5);
            let w_semi = measure.width("工业面板", FontStyle::Semibold, 13.5);
            assert!(w_reg > 30.0 && w_semi > 30.0);
            let w1 = measure.width("111.1", FontStyle::MonoNumeric, 12.5);
            let w8 = measure.width("888.8", FontStyle::MonoNumeric, 12.5);
            assert!((w1 - w8).abs() < 0.01, "等宽数字宽度不一致: {w1} vs {w8}");
        });
    }
}
