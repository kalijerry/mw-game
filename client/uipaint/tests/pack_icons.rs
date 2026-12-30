//! 物品图标用到才读：包的覆盖顺序、损坏文件的退路和现画补图。

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mw_uipaint::PackIcons;

fn pack(tag: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-icons-{tag}-{}", std::process::id()));
    fs::create_dir_all(dir.join("textures/item")).unwrap();
    for (name, bytes) in files {
        let path = dir.join("textures/item").join(format!("{name}.png"));
        fs::write(path, bytes).unwrap();
    }
    dir
}

fn png_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[1, 2, 3, 255]).unwrap();
    writer.finish().unwrap();
    out
}

#[test]
fn icons_load_on_first_use_and_fall_back_in_order() {
    let (items, _) = mw_sandbox::builtin().unwrap();
    let mut ids = items.ids();
    let (filed, broken, drawn) = (
        ids.next().unwrap(),
        ids.next().unwrap(),
        ids.next().unwrap(),
    );
    let name = |id| items.get(id).icon_name();
    let good = png_bytes();
    let below = pack(
        "below",
        &[(name(filed), &good[..]), (name(broken), &good[..])],
    );
    let above = pack("above", &[(name(broken), &b"not a png"[..])]);

    let ctx = egui::Context::default();
    let dirs: [&Path; 2] = [&below, &above];
    let dirs = dirs.map(Path::to_path_buf);
    let mut icons = PackIcons::load(&ctx, &dirs, &items);
    let calls = Rc::new(Cell::new(0));
    let counted = calls.clone();
    icons.fill(move |_| {
        counted.set(counted.get() + 1);
        Some((1, vec![255; 4]))
    });
    assert_eq!((icons.loaded(), calls.get()), (0, 0), "开局什么都不读");

    assert!(icons.has(filed) && icons.has(broken));
    assert_eq!(calls.get(), 0, "有文件的不现画");
    assert_eq!(icons.take_problems().len(), 1);

    assert!(icons.has(drawn) && icons.has(drawn));
    assert_eq!((icons.loaded(), calls.get()), (3, 1), "只画一次");
    fs::remove_dir_all(&below).unwrap();
    fs::remove_dir_all(&above).unwrap();
}

/// 用相同命令重复画一帧，检查静止画面的缓存也会应用后台结果。
fn paint_items(
    ctx: &egui::Context,
    cache: &std::cell::RefCell<mw_uipaint::PaintCache>,
    icons: &PackIcons,
    ids: &[mw_items::ItemId],
) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900., 600.),
        )),
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ui| {
        let mut commands = mw_ui::DrawList::default();
        for (i, &item) in ids.iter().enumerate() {
            let rect = mw_ui::Rect::new(i as f32 * 12., 0., 12., 12.);
            commands.item(rect, item, mw_ui::draw::Color::rgb(0xaa7755));
        }
        cache
            .borrow_mut()
            .paint(ui.painter(), &mut commands, 1., egui::Vec2::ZERO, icons);
    });
}

#[test]
fn prepared_icons_replace_cached_fallbacks_and_keep_override_order() {
    use mw_uipaint::IconOrigin;
    use std::sync::{mpsc, Mutex};
    use std::time::{Duration, Instant};

    let (items, _) = mw_sandbox::builtin().unwrap();
    let ids: Vec<_> = items.ids().take(4).collect();
    let [drawn, broken, missing, built_in] = ids[..] else {
        panic!("需要四种物品");
    };
    let name = |id| items.get(id).icon_name();
    let good = png_bytes();
    let below = pack("async-below", &[(name(broken), &good)]);
    let above = pack(
        "async-above",
        &[(name(broken), b"broken"), (name(missing), b"broken")],
    );
    let default = pack("async-default", &[(name(built_in), &good)]);

    let ctx = egui::Context::default();
    let cache = std::cell::RefCell::new(mw_uipaint::PaintCache::default());
    let (started, working) = mpsc::channel();
    let (resume, release) = mpsc::channel();
    let release = Mutex::new(release);
    let drawn_name = name(drawn).to_owned();
    let icons = PackIcons::load(&ctx, &[below.clone(), above.clone()], &items)
        .with_default_pack(default.clone())
        .with_background(move |key| {
            if key == drawn_name {
                started.send(()).unwrap();
                release
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
                return Some((1, vec![255; 4]));
            }
            None
        });

    paint_items(&ctx, &cache, &icons, &ids);
    working.recv_timeout(Duration::from_secs(5)).unwrap();
    paint_items(&ctx, &cache, &icons, &ids);
    assert_eq!(icons.loaded(), 0, "后台未完成时仍可绘制");

    resume.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while icons.loaded() != 3 {
        assert!(Instant::now() < deadline, "静止画面未应用后台图标");
        paint_items(&ctx, &cache, &icons, &ids);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(icons.origin(drawn), Some(IconOrigin::BlockIcon));
    assert_eq!(icons.origin(broken), Some(IconOrigin::PackPng));
    assert_eq!(icons.origin(built_in), Some(IconOrigin::DefaultPack));
    assert_eq!(icons.origin(missing), None);
    assert_eq!(icons.take_problems().len(), 2);
    for _ in 0..3 {
        paint_items(&ctx, &cache, &icons, &ids);
        assert!(!icons.has(missing));
        assert!(icons.take_problems().is_empty(), "坏图不重复读取");
    }

    let next = PackIcons::load(&ctx, &[], &items).with_error_texture();
    paint_items(&ctx, &cache, &next, &ids);
    assert_eq!(next.loaded(), ids.len(), "同样的绘制命令切包后重新解析");
    for dir in [below, above, default] {
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn full_background_queue_retries_a_still_visible_icon() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::{Duration, Instant};

    let (items, _) = mw_sandbox::builtin().unwrap();
    let ids: Vec<_> = items.ids().take(33).collect();
    assert_eq!(ids.len(), 33);
    let ctx = egui::Context::default();
    let cache = std::cell::RefCell::new(mw_uipaint::PaintCache::default());
    let (resume, release) = mpsc::channel();
    let release = Mutex::new(release);
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let icons = PackIcons::load(&ctx, &[], &items).with_background(move |_| {
        if counted.fetch_add(1, Ordering::Relaxed) == 0 {
            let _ = release.lock().unwrap().recv_timeout(Duration::from_secs(5));
        }
        Some((1, vec![255; 4]))
    });

    // 重复物品与满队列都应先画回退。等后台完成后，同样的命令还要补上最后一项。
    let mut commands = vec![ids[0]];
    commands.extend_from_slice(&ids);
    paint_items(&ctx, &cache, &icons, &commands);
    paint_items(&ctx, &cache, &icons, &commands);
    resume.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while icons.loaded() != ids.len() {
        assert!(Instant::now() < deadline, "被挤出的图标未重新入队");
        paint_items(&ctx, &cache, &icons, &commands);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(calls.load(Ordering::Relaxed), ids.len());
}
