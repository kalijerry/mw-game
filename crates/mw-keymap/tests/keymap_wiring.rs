//! 跨模块接线集成测试：scene、chord、keymap、scenes、extensions 组合契约。

use mw_keymap::{
    chord, split_chord, ActionDef, Extensions, Keymap, RegisterError, Ride, Scene, Target, Trigger,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

fn def(id: &str, scene: Scene, suggested: &str) -> ActionDef {
    ActionDef {
        id: id.into(),
        name: format!("name.{id}"),
        scene,
        suggested: suggested.into(),
    }
}

fn core_map() -> Keymap {
    let mut k = Keymap::default();
    for (id, scene, key) in [
        ("core:menu", Scene::Global, "KeyM"),
        ("core:bag", Scene::Global, "KeyE"),
        ("core:use", Scene::Play, "KeyF"),
        ("core:jump", Scene::Play, "Space"),
        ("core:view", Scene::Play, "F5"),
        ("core:boost", Scene::Flight, "KeyF"),
        ("core:drive", Scene::Vehicle(Ride::Ground), "KeyW"),
        ("core:anchor", Scene::Vehicle(Ride::Water), "KeyW"),
        ("core:hover", Scene::Vehicle(Ride::Air), "KeyW"),
        ("core:panel", Scene::Console, "KeyE"),
        ("core:trace", Scene::Debug, "KeyB"),
        ("core:zoom", Scene::Map, "KeyZ"),
        ("core:close", Scene::Window, "KeyX"),
        ("core:hammer", Scene::Tool("core:hammer".into()), "KeyF"),
    ] {
        k.add_builtin(def(id, scene, key)).unwrap();
    }
    k.share("core:view", Scene::Vehicle(Ride::Water));
    k
}

fn hit<'a>(k: &'a Keymap, key: &str, scene: &Scene, flying: bool) -> Option<&'a str> {
    k.resolve(key, scene, flying).map(|a| a.id.as_str())
}

#[test]
fn scene_clash_and_layer_matrix() {
    let ground = Scene::Vehicle(Ride::Ground);
    let water = Scene::Vehicle(Ride::Water);
    let air = Scene::Vehicle(Ride::Air);
    let tool_a = Scene::Tool("mod:a".into());
    let tool_b = Scene::Tool("mod:b".into());

    // Global 与除 Debug 外所有层重叠，且对称。
    assert!(!Scene::Global.clashes(&Scene::Debug));
    assert!(!Scene::Debug.clashes(&Scene::Global));
    assert!(Scene::Debug.clashes(&Scene::Debug));
    for s in [
        Scene::Play,
        Scene::Flight,
        ground.clone(),
        water.clone(),
        air.clone(),
        Scene::Console,
        Scene::Map,
        Scene::Window,
        tool_a.clone(),
    ] {
        assert!(Scene::Global.clashes(&s), "Global vs {s:?}");
        assert!(s.clashes(&Scene::Global), "{s:?} vs Global");
    }

    // 不同载具类型和不同工具互不冲突。
    assert!(!ground.clashes(&water));
    assert!(!water.clashes(&air));
    assert!(!tool_a.clashes(&tool_b));

    // 落层顺序覆盖 flying=false/true，且 Global 不重复。
    use Scene::{Debug, Flight, Global, Play};
    assert_eq!(Global.layers(false), vec![Global]);
    assert_eq!(Global.layers(true), vec![Global]);
    assert_eq!(Play.layers(false), vec![Play, Global]);
    assert_eq!(Flight.layers(true), vec![Flight, Play, Global]);
    assert_eq!(Debug.layers(false), vec![Debug, Play, Global]);
    assert_eq!(Debug.layers(true), vec![Debug, Flight, Play, Global]);
    assert_eq!(tool_a.layers(false), vec![tool_a.clone(), Play, Global]);
    assert_eq!(tool_a.layers(true), vec![tool_a, Flight, Play, Global]);
    assert_eq!(water.layers(true), vec![water, Global]);
}

#[test]
fn chord_edges_wire_into_keymap_resolution() {
    let full = chord(true, true, true, "KeyG");
    assert_eq!(full, "Ctrl+Alt+Shift+KeyG");
    assert_eq!(split_chord(&full), (true, true, true, "KeyG"));
    assert_eq!(split_chord("KeyG"), (false, false, false, "KeyG"));
    assert_eq!(split_chord(""), (false, false, false, ""));
    let messy = split_chord("Shift+Ctrl+Ctrl+Alt+KeyK");
    assert_eq!(messy, (true, true, true, "KeyK"));
    for mod_key in [
        "ControlLeft",
        "ControlRight",
        "AltLeft",
        "AltRight",
        "ShiftLeft",
        "ShiftRight",
    ] {
        assert_eq!(chord(true, true, true, mod_key), mod_key);
    }

    let mut k = core_map();
    let combo = chord(true, false, true, "KeyJ");
    assert!(k.bind("core:use", &combo));
    assert_eq!(hit(&k, &combo, &Scene::Flight, true), Some("core:use"));
    let hit_lookup = k.lookup(&combo, &[Scene::Play, Scene::Global]);
    assert_eq!(hit_lookup.map(|a| a.id.as_str()), Some("core:use"));
    assert_eq!(k.resolve("", &Scene::Play, false), None);
    assert_eq!(k.lookup(&combo, &[]), None);
    assert_eq!(k.lookup("", &[Scene::Play]), None);
}

#[test]
fn overrides_round_trip_and_preserve_uninstalled_extensions() {
    let mut k = core_map();
    // 绑定失败（Escape）不改变已有改键。
    assert!(k.bind("core:use", "KeyU"));
    assert!(!k.bind("core:use", "Escape"));
    assert_eq!(k.binding("core:use"), "KeyU");
    // 预先保存尚未安装扩展的改键和解绑记录。
    assert!(k.bind("ext:gadget", "KeyG"));
    k.unbind("core:jump");

    let saved: BTreeMap<String, String> = k.overrides().clone();
    assert_eq!(saved.get("ext:gadget").map(String::as_str), Some("KeyG"));
    assert_eq!(saved.get("core:jump").map(String::as_str), Some(""));

    // 模拟读盘恢复到新建表，再安装扩展；结果应与原状态确定性一致。
    let mut restored = core_map();
    restored.set_overrides(saved.clone());
    assert_eq!(restored.overrides(), &saved);
    assert_eq!(restored.binding("core:use"), "KeyU");
    assert_eq!(restored.binding("core:jump"), "");
    assert_eq!(restored.binding("ext:gadget"), "KeyG");

    let mut ext = Extensions::default();
    let gadget = def("ext:gadget", Scene::Play, "KeyR");
    ext.register(gadget).unwrap();
    ext.install(&mut restored);
    assert_eq!(restored.binding("ext:gadget"), "KeyG");
    assert_eq!(
        hit(&restored, "KeyG", &Scene::Play, false),
        Some("ext:gadget")
    );

    // 单个 reset 不影响其他改键；恢复后建议键仍可用。
    restored.reset("ext:gadget");
    assert_eq!(restored.binding("ext:gadget"), "KeyR");
    assert_eq!(restored.binding("core:use"), "KeyU");
    assert_eq!(restored.binding("core:jump"), "");

    // 全部重置。
    restored.reset_all();
    assert!(restored.overrides().is_empty());
    assert_eq!(restored.binding("core:use"), "KeyF");
    assert_eq!(restored.binding("core:jump"), "Space");
}

#[test]
fn extension_suggestions_react_dynamically_to_conflicts_and_debug_layer() {
    let mut k = core_map();
    // Global 默认 M 与 Debug 不重叠，所以 Debug 扩展可拿到 M。
    k.register(def("dbg:snap", Scene::Debug, "KeyM")).unwrap();
    assert_eq!(k.binding("dbg:snap"), "KeyM");
    assert!(k.conflicts("dbg:snap").is_empty());
    assert!(!k.yields("dbg:snap"));

    // 两个同层扩展抢同一个建议键；第一家拿走，第二家让位。
    k.register(def("ext:first", Scene::Play, "KeyE")).unwrap();
    k.register(def("ext:second", Scene::Play, "KeyE")).unwrap();
    assert_eq!(k.binding("ext:first"), "");
    assert_eq!(k.binding("ext:second"), "");

    // 玩家把全局背包解绑后，第一家自动拿到建议键，第二家继续让位。
    k.unbind("core:bag");
    assert_eq!(k.binding("ext:first"), "KeyE");
    assert_eq!(k.binding("ext:second"), "");

    // 玩家把第一家改走后，第二家自动拿到建议键。
    assert!(k.bind("ext:first", "KeyP"));
    assert_eq!(k.binding("ext:second"), "KeyE");

    // 未绑定与未知 id 不报冲突、不让位。
    assert!(k.conflicts("missing:id").is_empty());
    assert!(!k.yields("missing:id"));
    assert_eq!(k.binding("missing:id"), "");
    k.unbind("core:use");
    assert!(k.conflicts("core:use").is_empty());
}

#[test]
fn availability_share_isolation_and_primary_filtering() {
    let mut k = core_map();
    let water = Scene::Vehicle(Ride::Water);
    let ground = Scene::Vehicle(Ride::Ground);
    let tool = Scene::Tool("core:hammer".into());

    // share 只对指定载具生效，不泄漏到其他 Ride。
    assert!(k.available("core:view", &water, false));
    assert!(!k.available("core:view", &ground, false));
    assert!(!k.available("core:boost", &tool, false));
    assert!(k.available("core:boost", &tool, true));
    assert!(!k.available("missing:id", &Scene::Play, false));

    // 解绑后 available 仍为 true，但 actions_in 与 primary 不列出。
    k.unbind("core:anchor");
    assert!(k.available("core:anchor", &water, false));
    let water_ids: Vec<&str> = k
        .actions_in(&water, false)
        .into_iter()
        .map(|a| a.id.as_str())
        .collect();
    assert!(!water_ids.contains(&"core:anchor"));
    assert!(water_ids.contains(&"core:view"));

    // set_primary 后者覆盖前者，且受 max 截断。
    k.set_primary(water.clone(), &["core:anchor", "core:view"]);
    k.set_primary(water.clone(), &["core:view", "core:bag", "core:anchor"]);
    let picked: Vec<&str> = k
        .primary(&water, false, 4)
        .into_iter()
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(picked, vec!["core:view", "core:bag"]);
    assert!(k.primary(&water, false, 0).is_empty());
}

#[test]
fn extensions_validation_ordering_and_large_coords() {
    let mut ext = Extensions::default();
    for bad in ["", ":", ":onlyname", "onlyns:", "nocolon"] {
        assert!(matches!(
            ext.register(def(bad, Scene::Play, "")),
            Err(RegisterError::BadId(_))
        ));
    }
    ext.register(def("pack:a", Scene::Play, "KeyR")).unwrap();
    ext.register(def("pack:b", Scene::Play, "KeyV")).unwrap();
    assert!(matches!(
        ext.register(def("pack:a", Scene::Play, "KeyT")),
        Err(RegisterError::Duplicate(_))
    ));
    // 不覆盖内置同名动作，且按插入顺序列出已登记菜单项。
    ext.register(def("core:use", Scene::Play, "KeyY")).unwrap();
    ext.add_block_item("pack:bench", "pack:b");
    ext.add_block_item("pack:bench", "pack:missing");
    ext.add_block_item("pack:bench", "pack:a");
    let menu: Vec<&str> = ext
        .block_items("pack:bench")
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(menu, vec!["pack:b", "pack:a"]);

    let mut k = core_map();
    let count_before = k.actions().count();
    ext.install(&mut k);
    assert_eq!(k.actions().count(), count_before + 2);
    assert_eq!(k.binding("core:use"), "KeyF");

    // 多个监听器按订阅顺序收到同一命名空间的触发，支持 64 位边界坐标。
    let log = Rc::new(RefCell::new(Vec::new()));
    let log1 = log.clone();
    ext.subscribe("pack", move |t| {
        log1.borrow_mut().push((1u8, t.action.clone()))
    });
    let log2 = log.clone();
    ext.subscribe("pack", move |t| {
        log2.borrow_mut().push((2u8, t.action.clone()))
    });

    let trig = Trigger {
        action: "pack:a".into(),
        target: Some(Target {
            block: "pack:bench".into(),
            pos: [i64::MIN, 0, i64::MAX],
        }),
    };
    assert!(ext.fire(&trig));
    assert!(!ext.fire(&Trigger {
        action: "no_colon".into(),
        target: None,
    }));
    assert_eq!(
        *log.borrow(),
        vec![(1, "pack:a".to_string()), (2, "pack:a".to_string())]
    );
}
