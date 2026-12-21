//! 场景分层、扩展建议键让位、冲突查询。

use mw_keymap::{chord, split_chord, ActionDef, Keymap, RegisterError, Scene};

fn def(id: &str, scene: Scene, key: &str) -> ActionDef {
    ActionDef {
        id: id.into(),
        name: id.into(),
        scene,
        suggested: key.into(),
    }
}

fn base() -> Keymap {
    let mut k = Keymap::default();
    k.add_builtin(def("mw:inventory", Scene::Global, "KeyE"))
        .unwrap();
    k.add_builtin(def("mw:drop", Scene::Play, "KeyQ")).unwrap();
    k
}

#[test]
fn extension_suggestion_never_takes_an_occupied_key() {
    let mut k = base();
    k.register(def("a:one", Scene::Play, "KeyE")).unwrap();
    k.register(def("a:two", Scene::Play, "KeyR")).unwrap();
    k.register(def("b:three", Scene::Play, "KeyR")).unwrap();
    k.register(def("b:window", Scene::Window, "KeyQ")).unwrap();
    assert_eq!(k.binding("a:one"), "");
    assert_eq!(k.binding("a:two"), "KeyR");
    assert_eq!(k.binding("b:three"), "");
    // 不同层同键不冲突。
    assert_eq!(k.binding("b:window"), "KeyQ");
    assert!(k.conflicts("b:window").is_empty());
    // 玩家占走的键，扩展也让开。
    k.bind("mw:drop", "KeyR");
    assert_eq!(k.binding("a:two"), "");
}

#[test]
fn player_conflicts_are_kept_and_reported() {
    let mut k = base();
    k.bind("mw:drop", "KeyE");
    assert_eq!(k.conflicts("mw:drop")[0].id, "mw:inventory");
    let hit = k.lookup("KeyE", &[Scene::Play, Scene::Global]).unwrap();
    assert_eq!(hit.id, "mw:drop");
    k.unbind("mw:drop");
    assert_eq!(k.binding("mw:drop"), "");
    assert!(k.conflicts("mw:inventory").is_empty());
    k.reset_all();
    assert_eq!(k.binding("mw:drop"), "KeyQ");
}

#[test]
fn ids_are_namespaced_and_unique() {
    let mut k = base();
    assert!(matches!(
        k.register(def("plain", Scene::Play, "")),
        Err(RegisterError::BadId(_))
    ));
    assert!(matches!(
        k.register(def("mw:drop", Scene::Play, "")),
        Err(RegisterError::Duplicate(_))
    ));
}

#[test]
fn chords_round_trip() {
    let c = chord(true, false, true, "KeyG");
    assert_eq!(c, "Ctrl+Shift+KeyG");
    assert_eq!(split_chord(&c), (true, false, true, "KeyG"));
    assert_eq!(chord(true, false, false, "ShiftLeft"), "ShiftLeft");
}
