//! 只用隔离目录。预览和进世界都通过生产的衣橱校验。
use super::*;
use serde_json::json;
use std::fs;
use std::sync::Arc;

fn layers() -> [PathBuf; 1] {
    [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/default")]
}

#[test]
fn entering_the_editor_keeps_every_pose_and_reuses_the_preview() {
    let mut plain = Room::open(&layers(), "smith").unwrap();
    let mut copy = Room::open(&layers(), "smith").unwrap();
    for id in ["smith", "ranger", "suit", "dawnwing", "redleaf"] {
        assert!(plain.select(id) && copy.select(id));
        copy.edit().unwrap();
        let item = copy.editor.as_ref().unwrap().preview.clone();
        for (mode, yaw, zoom) in [
            (Motion::Idle, 0.32, 1.),
            (Motion::Run, 1.55, 0.55),
            (Motion::Jump, 3.18, 1.3),
        ] {
            plain.camera(yaw, zoom);
            copy.camera(yaw, zoom);
            assert!(
                plain.picture(mode, 0.1).pixels == copy.picture(mode, 0.1).pixels,
                "{id} {mode:?}"
            );
            assert!(Arc::ptr_eq(&item, &copy.editor.as_ref().unwrap().preview));
        }
        copy.editor = None;
    }
}

#[test]
fn bad_edits_and_failed_saves_leave_the_source_and_draft_usable() {
    let tmp = tempfile::tempdir().unwrap();
    let mut room = Room::open_in(&layers(), "redleaf", tmp.path().into()).unwrap();
    let source = room.catalog.sources["redleaf"].clone();
    room.edit().unwrap();
    assert!(!room.select("smith"));
    assert!(room.reload(&layers()).is_err());
    assert!(room.apply(|_| panic!("草稿不能应用")).is_err());
    let editor = room.editor.as_mut().unwrap();
    let before = editor.part().clone();
    let mut part = before.clone();
    part["from"][1] = json!(-161);
    editor.change(part);
    assert!(editor.error.is_some());
    assert_eq!(editor.part(), &before);
    let mut part = before.clone();
    part["texture"] = json!("metal");
    editor.change(part.clone());
    editor.reset(false);
    assert_eq!(editor.part(), &before);
    editor.change(part.clone());
    editor.index += 1;
    editor.reset(true);
    editor.index -= 1;
    assert_eq!(editor.part(), &before);
    editor.change(part);
    for name in [
        " ",
        "a\nb",
        &"字".repeat(33),
        source["name"].as_str().unwrap(),
    ] {
        room.editor.as_mut().unwrap().name = name.to_owned();
        assert!(room.save_copy().is_err());
    }
    let dir = tmp.path().join("outfits");
    assert!(!dir.exists());
    fs::write(&dir, "留住").unwrap();
    room.editor.as_mut().unwrap().name = "春风".into();
    assert!(room.save_copy().is_err());
    assert_eq!(fs::read_to_string(&dir).unwrap(), "留住");
    fs::remove_file(&dir).unwrap();
    room.save_copy().unwrap();
    assert_eq!(room.catalog.sources["redleaf"], source);
    let id = room.selected().to_owned();
    let path = dir.join(format!("{id}.json"));
    let first = fs::read(&path).unwrap();
    room.edit().unwrap();
    room.editor.as_mut().unwrap().name = "春风".into();
    assert!(room.save_copy().is_err());
    room.editor.as_mut().unwrap().name = "秋叶".into();
    room.save_copy().unwrap();
    assert_ne!(room.selected(), id);
    assert_eq!(first, fs::read(&path).unwrap());
    fs::write(path, "{").unwrap();
    let mut book = FigureBook::default();
    let errors = personal::load(tmp.path(), &mut book, |_, _| {});
    assert_eq!(errors.len(), 1);
    assert!(book.outfit(&id).is_none());
    assert_eq!(book.outfit(room.selected()).unwrap().name, "秋叶");
    let restored = Room::open_in(&layers(), &id, tmp.path().into()).unwrap();
    assert_eq!(restored.selected(), "smith");
    assert!(restored.ids("").any(|key| key == room.selected()));
}

#[test]
fn personal_files_cannot_replace_pack_entries_or_bypass_limits() {
    let tmp = tempfile::tempdir().unwrap();
    let mut room = Room::open_in(&layers(), "redleaf", tmp.path().into()).unwrap();
    let dir = tmp.path().join("outfits");
    fs::create_dir(&dir).unwrap();
    let fake = personal::encode("redleaf", &room.catalog.sources["dawnwing"]);
    fs::write(dir.join("local_fake.json"), fake).unwrap();
    fs::write(dir.join("local_big.json"), vec![b' '; 1024 * 1024 + 1]).unwrap();
    room.reload(&layers()).unwrap();
    assert_eq!(room.catalog.warnings.len(), 2);
    assert_eq!(
        room.catalog.book.outfit("redleaf").unwrap().style,
        Style::Ranger
    );
}
