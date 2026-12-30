//! 无头客户端验收：放入样例模型包 → 试衣间鼠标键盘选中预览并应用 → 异常包不崩溃且保留可用外观。

use mw_desktop::fitting::{Motion, Room, Window};
use std::fs;
use std::path::{Path, PathBuf};

fn base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default")
}

fn sample_zip() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/guides/samples/sample_traveler.zip")
}

fn screen() -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1024., 640.),
        )),
        ..Default::default()
    }
}

fn click_at(window: &mut Window, pos: egui::Pos2, save_to: &Path) -> (bool, egui::FullOutput) {
    let ctx = egui::Context::default();
    let mut closed = false;
    let mut last = egui::FullOutput::default();
    for pressed in [None, Some(true), Some(false)] {
        let mut raw = screen();
        raw.events.push(egui::Event::PointerMoved(pos));
        if let Some(pressed) = pressed {
            raw.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        last = ctx.run_ui(raw, |root| {
            closed = window.show(root, |id| fs::write(save_to, id).map_err(|e| e.to_string()));
        });
        if closed {
            break;
        }
    }
    (closed, last)
}

#[test]
fn sample_model_pack_previews_custom_textures_and_applies_via_ui() {
    let tmp = tempfile::tempdir().unwrap();
    let packs_dir = tmp.path().join("player_models");
    fs::create_dir(&packs_dir).unwrap();
    fs::copy(sample_zip(), packs_dir.join("sample_traveler.zip")).unwrap();

    let mut room = Room::open_in(&[base()], "smith", tmp.path().to_path_buf()).unwrap();
    assert!(room.warnings().is_empty(), "{:?}", room.warnings());
    assert!(room.ids("").any(|id| id == "sample_traveler"));
    assert_eq!(room.author("sample_traveler"), Some("示例工坊"));

    let smith_img = room.picture(Motion::Idle, 0.);
    assert!(room.select("sample_traveler"));
    let pack_img = room.picture(Motion::Idle, 0.);
    assert!(smith_img.pixels != pack_img.pixels);
    // 样例 coat.png 为青绿色 (28, 152, 168)，确认预览确实渲染了自定义 PNG 贴图（考虑光照衰减）。
    let has_teal = pack_img
        .pixels
        .iter()
        .any(|p| p.a() > 0 && p.g() > p.r().saturating_add(40) && p.b() > p.r().saturating_add(40));
    assert!(has_teal, "预览图像未体现样例包自定义青绿色外套贴图");

    let save_file = tmp.path().join("outfit.txt");
    let mut window = Window::ready(room, Motion::Idle);
    // 用键盘在搜索框中筛选样例包名称。
    let ctx = egui::Context::default();
    let mut typed = screen();
    typed
        .events
        .push(egui::Event::Text("sample_traveler".into()));
    let _ = ctx.run_ui(typed, |root| {
        let _ = window.show(root, |_| Ok(()));
    });
    let (closed, _) = click_at(&mut window, egui::pos2(920., 608.), &save_file);
    assert!(closed);
    assert_eq!(fs::read_to_string(&save_file).unwrap(), "sample_traveler");
}

#[test]
fn broken_missing_and_overlimit_packs_show_warnings_and_keep_choice_usable() {
    let tmp = tempfile::tempdir().unwrap();
    let packs_dir = tmp.path().join("player_models");
    fs::create_dir(&packs_dir).unwrap();
    fs::copy(sample_zip(), packs_dir.join("sample_traveler.zip")).unwrap();
    fs::write(packs_dir.join("corrupt.zip"), b"broken zip bytes").unwrap();
    fs::write(
        packs_dir.join("oversized.zip"),
        vec![0u8; 4 * 1024 * 1024 + 1],
    )
    .unwrap();
    fs::write(packs_dir.join("local_bad.zip"), b"bad").unwrap();

    let room = Room::open_in(&[base()], "sample_traveler", tmp.path().to_path_buf()).unwrap();
    assert_eq!(room.selected(), "sample_traveler");
    assert_eq!(room.warnings().len(), 3, "{:?}", room.warnings());
    let joined = room.warnings().join("\n");
    for name in ["corrupt.zip", "oversized.zip", "local_bad.zip"] {
        assert!(joined.contains(name), "{joined}");
    }

    // 确认无头 UI 在存在多个错误包时仍可正常渲染与取消，不崩溃。
    let save_file = tmp.path().join("outfit.txt");
    let mut window = Window::ready(room, Motion::Idle);
    let (closed, out) = click_at(&mut window, egui::pos2(750., 608.), &save_file);
    assert!(closed);
    assert!(!out.shapes.is_empty());

    // 若已选包本身损坏，重新打开时应安全回退到 smith 并提示错误。
    fs::write(packs_dir.join("sample_traveler.zip"), b"corrupted").unwrap();
    let recovered = Room::open_in(&[base()], "sample_traveler", tmp.path().to_path_buf()).unwrap();
    assert_eq!(recovered.selected(), "smith");
    assert!(recovered
        .warnings()
        .iter()
        .any(|w| w.contains("sample_traveler.zip")));
}
