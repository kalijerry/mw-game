//! 主菜单的独立试衣入口，不依赖已有世界。
use mw_ui::{Button, DrawCmd, DrawList, Settings, Title, TitleAction, UiEvent};

#[test]
fn fitting_room_opens_on_short_and_wide_screens() {
    for size in [(640., 320.), (844., 420.), (960., 540.), (1280., 800.)] {
        let mut t = Title::new(size, Settings::default(), false);
        let mut list = DrawList::default();
        t.draw(&mut list);
        let (x, y) = list
            .cmds
            .iter()
            .find_map(|c| match c {
                DrawCmd::Text { x, y, text, .. } if text == "试衣间" => Some((*x, *y + 6.)),
                _ => None,
            })
            .unwrap();
        assert!(y > 0. && y < size.1);
        t.event(&UiEvent::Move { x, y });
        let actions = t.event(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        });
        assert_eq!(actions, [TitleAction::FittingRoom]);
    }
}

use mw_desktop::fitting::{Motion, Room, Window};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

fn base() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default")
}

fn layer(dir: &Path, id: &str, model: &Value) -> PathBuf {
    let target = dir.join(id);
    fs::create_dir_all(target.join("models")).unwrap();
    let manifest = json!({"format_version":1,"id":id,"name":id,"tile_size":16});
    fs::write(target.join("pack.json"), manifest.to_string()).unwrap();
    let book = json!({"format":1,"unit":40,"models":{"trail":model}});
    fs::write(target.join("models/wardrobe.json"), book.to_string()).unwrap();
    target
}

#[test]
fn layered_outfit_keeps_the_last_good_preview_and_commits_only_on_apply() {
    let tmp = tempfile::tempdir().unwrap();
    let source = fs::read_to_string(base().join("models/wardrobe.json")).unwrap();
    let outfits: Value = serde_json::from_str(&source).unwrap();
    let lower = &outfits["models"]["dawnwing"];
    let upper = &outfits["models"]["redleaf"];
    let mut layers = vec![base(), layer(tmp.path(), "under", lower)];
    let mut room = Room::open(&layers, "removed").unwrap();
    assert_eq!(room.selected(), "smith");
    assert_eq!(room.ids(" TRai ").collect::<Vec<_>>(), ["trail"]);
    assert!(!room.select("absent"));
    assert!(room.select("trail"));
    let old = room.picture(Motion::Idle, 0.);
    layers.push(layer(tmp.path(), "over", upper));
    room.reload(&layers).unwrap();
    let good = room.picture(Motion::Idle, 0.);
    assert!(old.pixels != good.pixels);
    assert!(good.pixels.iter().filter(|p| p.a() > 0).count() > 1000);
    let mut broken = upper.clone();
    broken["joints"][0]["spring"]["frequency"] = json!(0.);
    layers.push(layer(tmp.path(), "broken", &broken));
    let why = room.reload(&layers).unwrap_err();
    for fragment in [
        "broken",
        "wardrobe.json",
        "trail",
        "joints[0].spring.frequency",
    ] {
        assert!(why.contains(fragment), "{why}");
    }
    assert_eq!(room.selected(), "trail");
    assert!(good.pixels == room.picture(Motion::Idle, 0.).pixels);

    room.camera(2.8, 1.);
    let back = room.picture(Motion::Idle, 0.);
    room.camera(2.8, 0.65);
    let small = room.picture(Motion::Idle, 0.);
    assert!(good.pixels != back.pixels && back.pixels != small.pixels);
    let area = |image: &egui::ColorImage| image.pixels.iter().filter(|p| p.a() > 0).count();
    assert!(area(&small) < area(&back));
    let run = room.picture(Motion::Run, 0.1);
    let jump = room.picture(Motion::Jump, 0.1);
    assert!(run.pixels != small.pixels && run.pixels != jump.pixels);
    layer(tmp.path(), "broken", lower);
    room.reload(&layers).unwrap();
    room.camera(0.32, 1.);
    assert!(old.pixels == room.picture(Motion::Idle, 0.).pixels);
    assert!(room.select("redleaf"));
    for _ in 0..8 {
        let jump = room.picture(Motion::Jump, 0.1);
        assert!(jump.pixels[..jump.size[0]].iter().all(|p| p.a() == 0));
    }
    assert!(room.select("trail"));
    let file = tmp.path().join("outfit.txt");
    fs::write(&file, "ranger").unwrap();
    let mut window = Window::ready(room, Motion::Idle);
    assert!(click(&mut window, 750., &file));
    assert_eq!(fs::read_to_string(&file).unwrap(), "ranger");
    let mut window = Window::ready(Room::open(&layers, "trail").unwrap(), Motion::Idle);
    assert!(click(&mut window, 920., &file));
    assert_eq!(fs::read_to_string(file).unwrap(), "trail");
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

fn click(window: &mut Window, x: f32, file: &Path) -> bool {
    let ctx = egui::Context::default();
    let pos = egui::pos2(x, 608.);
    let mut closed = false;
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
        let _ = ctx.run_ui(raw, |root| {
            closed = window.show(root, |id| fs::write(file, id).map_err(|e| e.to_string()));
        });
        if closed {
            break;
        }
    }
    closed
}

#[test]
fn moving_preview_updates_one_texture_without_accumulating_meshes() {
    let room = Room::open(&[base()], "redleaf").unwrap();
    let mut window = Window::ready(room, Motion::Run);
    let ctx = egui::Context::default();
    let mut id = None;
    let mut shape_count = None;
    for i in 0..6 {
        let mut input = screen();
        input.time = Some(f64::from(i) * 0.08);
        let out = ctx.run_ui(input, |ui| {
            assert!(!window.show(ui, |_| panic!("预览不能保存")));
        });
        let preview: Vec<_> = out
            .textures_delta
            .set
            .iter()
            .filter(|(_, delta)| delta.image.size() == [320, 400])
            .map(|(texture, delta)| (*texture, delta.pos))
            .collect();
        assert_eq!(preview.len(), 1);
        let (texture, position) = preview[0];
        assert_eq!(*id.get_or_insert(texture), texture);
        assert_eq!(position, (i > 0).then_some([0, 0]));
        if i > 0 {
            let count = out.shapes.len();
            assert_eq!(*shape_count.get_or_insert(count), count);
        }
    }
}

#[test]
fn photograph_fitting_room_on_request() {
    let Some(dir) = std::env::var_os("MW_FITTING_SHOTS").map(PathBuf::from) else {
        return;
    };
    fs::create_dir_all(&dir).unwrap();
    let ctx = egui::Context::default();
    let mut fonts = egui::FontDefinitions::default();
    let font = fs::read(base().join("../../fonts/cjk.ttf")).unwrap();
    fonts
        .font_data
        .insert("local".into(), egui::FontData::from_owned(font).into());
    for family in fonts.families.values_mut() {
        family.push("local".into());
    }
    ctx.set_fonts(fonts);
    let mut renderer = mw_graphics::Renderer::offscreen([1024, 640], false).unwrap();
    let frame = mw_scene::scene::Frame {
        eye: glam::DVec3::ZERO,
        forward: glam::Vec3::Z,
        up: glam::Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 0.,
    };
    for (name, yaw, zoom, action) in [
        ("front", 0.35, 1., Motion::Idle),
        ("run", 1.1, 1., Motion::Run),
        ("jump", 2.7, 1., Motion::Jump),
    ] {
        let mut room = Room::open(&[base()], "redleaf").unwrap();
        room.camera(yaw, zoom);
        for _ in 0..3 {
            room.picture(action, 0.1);
        }
        let mut window = Window::ready(room, action);
        let out = ctx.run_ui(screen(), |ui| {
            window.show(ui, |_| panic!("拍照不能应用"));
        });
        let path = dir.join(format!("{name}.png"));
        renderer.draw(&frame, &ctx, out, Some(&path)).unwrap();
        assert!(path.metadata().unwrap().len() > 0);
    }
}

#[test]
fn preview_tiles_respect_size_and_reject_unsafe_or_corrupt_icons() {
    use mw_graphics::voxel::pack_load::preview_tile;
    let root = tempfile::tempdir().unwrap();
    let pack = root.path().join("coat");
    let item = pack.join("textures/item");
    let tuned = pack.join("sizes/32/textures/item");
    fs::create_dir_all(&item).unwrap();
    fs::create_dir_all(&tuned).unwrap();
    let source = base().join("textures/item");
    fs::copy(source.join("player_smith_boot.png"), item.join("x.png")).unwrap();
    fs::copy(source.join("player_smith_accent.png"), tuned.join("x.png")).unwrap();
    let texture = |size| preview_tile(&pack, size, "item/x").unwrap().unwrap().px;
    assert_ne!(texture(None), texture(Some(32)));
    assert_eq!(texture(None), texture(Some(64)));
    for bad in ["item/../x", "item//x", "/abs", "C:\\file", ".."] {
        assert!(preview_tile(&pack, None, bad).is_err());
    }
    fs::write(item.join("x.png"), "broken").unwrap();
    assert!(preview_tile(&pack, None, "item/x").is_err());
    assert!(preview_tile(&pack, Some(32), "item/x").unwrap().is_some());
    #[cfg(unix)]
    {
        let out = root.path().join("out.png");
        fs::copy(source.join("player_smith_boot.png"), &out).unwrap();
        std::os::unix::fs::symlink(out, item.join("y.png")).unwrap();
        assert!(preview_tile(&pack, None, "item/y").is_err());
    }
}
