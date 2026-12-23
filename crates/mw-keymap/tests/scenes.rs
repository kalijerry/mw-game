//! 按场景认键：落层、覆盖、保留键、放行和主要动作。

use mw_keymap::{ActionDef, Keymap, Ride, Scene};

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
    for (id, scene, key) in [
        ("mw:chat", Scene::Global, "KeyT"),
        ("mw:bag", Scene::Global, "KeyE"),
        ("mw:jump", Scene::Play, "Space"),
        ("mw:copy", Scene::Play, "KeyG"),
        ("mw:view", Scene::Play, "F5"),
        ("mw:dash", Scene::Flight, "KeyG"),
        ("mw:brake", Scene::Vehicle(Ride::Ground), "Space"),
        ("mw:turn", Scene::Console, "KeyE"),
        ("mw:wrench", Scene::Tool("base:wrench".into()), "Space"),
    ] {
        k.add_builtin(def(id, scene, key)).unwrap();
    }
    k.reserve("Escape");
    k.reserve("F9");
    k.guard("mw:chat");
    k.share("mw:view", Scene::Vehicle(Ride::Ground));
    k
}

fn hit<'a>(k: &'a Keymap, chord: &str, scene: Scene, flying: bool) -> Option<&'a str> {
    k.resolve(chord, &scene, flying).map(|a| a.id.as_str())
}

#[test]
fn upper_scenes_cover_lower_ones_and_fall_through_otherwise() {
    let k = base();
    let car = Scene::Vehicle(Ride::Ground);
    let wrench = Scene::Tool("base:wrench".into());
    assert_eq!(hit(&k, "KeyG", Scene::Play, false), Some("mw:copy"));
    assert_eq!(hit(&k, "KeyG", Scene::Flight, true), Some("mw:dash"));
    assert_eq!(hit(&k, "Space", Scene::Flight, true), Some("mw:jump"));
    assert_eq!(hit(&k, "Space", car.clone(), false), Some("mw:brake"));
    assert_eq!(hit(&k, "KeyG", car.clone(), false), None);
    assert_eq!(hit(&k, "F5", car.clone(), false), Some("mw:view"));
    assert_eq!(hit(&k, "KeyE", car, false), Some("mw:bag"));
    assert_eq!(hit(&k, "KeyE", Scene::Console, false), Some("mw:turn"));
    assert_eq!(hit(&k, "Space", wrench.clone(), false), Some("mw:wrench"));
    assert_eq!(hit(&k, "KeyG", wrench.clone(), false), Some("mw:copy"));
    assert_eq!(hit(&k, "KeyG", wrench, true), Some("mw:dash"));
}

#[test]
fn reserved_keys_cannot_be_taken_by_a_scene() {
    let mut k = base();
    for key in ["Escape", "F9", "KeyT"] {
        assert!(!k.bind("mw:brake", key), "{key}");
        assert_eq!(k.binding("mw:brake"), "Space");
    }
    // 导入的旧方案里带着保留键，也只认全局动作。
    k.set_overrides([("mw:copy".to_string(), "KeyT".to_string())].into());
    assert_eq!(hit(&k, "KeyT", Scene::Play, false), Some("mw:chat"));
    // 全局动作改了键，保护跟着走。
    k.reset_all();
    assert!(k.bind("mw:chat", "KeyY"));
    assert!(!k.bind("mw:jump", "KeyY"));
    assert!(k.bind("mw:jump", "KeyT"));
    // 扩展的建议键撞上保留键时不绑。
    k.register(def("a:x", Scene::Play, "F9")).unwrap();
    k.register(def("a:y", Scene::Global, "F9")).unwrap();
    assert_eq!(k.binding("a:x"), "");
    assert_eq!(k.binding("a:y"), "F9");
}

#[test]
fn conflicts_only_count_the_same_scene_or_global() {
    let mut k = base();
    assert!(k.conflicts("mw:copy").is_empty());
    assert!(k.conflicts("mw:brake").is_empty());
    k.bind("mw:copy", "KeyE");
    assert_eq!(k.conflicts("mw:copy")[0].id, "mw:bag");
}

#[test]
fn queries_list_what_the_scene_can_press() {
    let mut k = base();
    let ids = |v: Vec<&ActionDef>| v.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
    let flight = ids(k.actions_in(&Scene::Flight, true));
    // 飞行里 G 归冲刺，下层的复制按不出来，不列。
    assert_eq!(flight[0], "mw:dash");
    assert!(!flight.contains(&"mw:copy".to_string()));
    assert!(flight.contains(&"mw:jump".to_string()));
    let car = Scene::Vehicle(Ride::Ground);
    assert_eq!(ids(k.primary(&car, false, 4)), ["mw:brake"]);
    k.set_primary(car.clone(), &["mw:view", "mw:brake", "mw:copy"]);
    assert_eq!(ids(k.primary(&car, false, 4)), ["mw:view", "mw:brake"]);
    assert_eq!(k.primary(&car, false, 1).len(), 1);
}
