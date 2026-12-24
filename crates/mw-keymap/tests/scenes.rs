//! 按场景认键：落层、覆盖、玩家改键优先、放行和主要动作。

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
fn a_key_the_player_chose_beats_another_default() {
    let mut k = base();
    // 玩家把步行层的跳绑到全局聊天的默认键上：认玩家的。
    assert!(k.bind("mw:jump", "KeyT"));
    assert_eq!(hit(&k, "KeyT", Scene::Play, false), Some("mw:jump"));
    assert!(k.yields("mw:chat"));
    // 全局动作绑到场景层默认键上，同样认玩家的。
    k.reset_all();
    assert!(k.bind("mw:bag", "KeyG"));
    assert_eq!(hit(&k, "KeyG", Scene::Play, false), Some("mw:bag"));
    assert_eq!(hit(&k, "KeyG", Scene::Flight, true), Some("mw:bag"));
    let scenes = [Scene::Play, Scene::Global];
    assert_eq!(k.lookup("KeyG", &scenes).unwrap().id, "mw:bag");
    // 不同场景互不让路。
    assert!(!k.yields("mw:turn"));
}

#[test]
fn only_escape_is_fixed() {
    let mut k = base();
    assert!(!k.bind("mw:jump", "Escape"));
    assert!(!k.bind("mw:chat", "Escape"));
    for key in ["F9", "Enter", "Tab", "KeyT"] {
        assert!(k.bind("mw:jump", key), "{key}");
    }
    k.register(def("a:x", Scene::Play, "Escape")).unwrap();
    assert_eq!(k.binding("a:x"), "");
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

#[test]
fn a_scene_default_may_cover_a_global_default() {
    let mut k = base();
    // 指挥台的转视角默认就盖住全局的背包键。
    assert!(k.conflicts("mw:turn").is_empty());
    assert!(k.conflicts("mw:bag").is_empty());
    assert!(!k.yields("mw:turn"));
    // 玩家把背包绑到同一个键上，才算撞上。
    k.bind("mw:bag", "KeyE");
    assert_eq!(k.conflicts("mw:turn")[0].id, "mw:bag");
    assert!(k.yields("mw:turn"));
}

#[test]
fn shared_actions_conflict_with_vehicle_keys_without_yielding_globally() {
    let mut k = base();
    // 载具动作绑到放行进载具层的 F5（切视角）时，两侧都能查出撞键。
    assert!(k.conflicts("mw:brake").is_empty());
    assert!(k.conflicts("mw:view").is_empty());
    k.bind("mw:brake", "F5");
    assert_eq!(k.conflicts("mw:brake")[0].id, "mw:view");
    assert_eq!(k.conflicts("mw:view")[0].id, "mw:brake");
    // 步行场景里的切视角本身没有被改掉，不应当全局让开。
    assert!(!k.yields("mw:view"));
    // 反向也一样：把放行动作改绑到载具动作正在用的键上同样报错。
    k.reset_all();
    k.bind("mw:view", "Space");
    assert!(k.conflicts("mw:view").iter().any(|a| a.id == "mw:brake"));
    assert!(k.conflicts("mw:brake").iter().any(|a| a.id == "mw:view"));
}
