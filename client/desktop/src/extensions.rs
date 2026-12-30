//! 客户端装配扩展按键动作的唯一位置。

use mw_keymap::{ActionDef, Extensions, Scene};
use mw_scene::voxel::figure::Gesture;

/// 搜索、轮盘分配和自定义键使用同一组动作。默认不占用任何实体键。
pub(crate) const GESTURES: [(&str, &str, Option<Gesture>); 4] = [
    ("figure:wave", "key.gesture.wave", Some(Gesture::Wave)),
    ("figure:point", "key.gesture.point", Some(Gesture::Point)),
    ("figure:halt", "key.gesture.halt", Some(Gesture::Halt)),
    ("figure:cancel", "key.gesture.cancel", None),
];

#[cfg(feature = "factory")]
pub(crate) const DEMO_SCENE: &str = "factory:demo_scene";

/// 玩法包在这里登记动作、菜单项和订阅，写法见 `crates/mw-keymap/README.md`。
pub fn build() -> Extensions {
    let mut extensions = Extensions::default();
    for (id, name, _) in GESTURES {
        extensions
            .register(ActionDef {
                id: id.into(),
                name: name.into(),
                scene: Scene::Play,
                suggested: String::new(),
            })
            .expect("手势标识必须有效且唯一");
    }
    #[cfg(feature = "factory")]
    extensions
        .register(ActionDef {
            id: DEMO_SCENE.into(),
            name: "按住查看机器演示".into(),
            scene: Scene::Global,
            suggested: "F12".into(),
        })
        .expect("演示动作标识必须有效且唯一");
    extensions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_gestures_can_be_found_and_bound_without_displacing_a_default_key() {
        let mut settings = mw_ui::Settings::default();
        build().install(settings.keys.keymap_mut());
        let entries = mw_ui::quick::runnable_entries(&settings, &Scene::Play, false);
        for (id, name, _) in GESTURES {
            let entry = entries.iter().find(|e| e.id == id).unwrap();
            assert_eq!(entry.label, mw_ui::i18n::tr(name));
            assert!(entry.hint.is_empty());
        }
        let map = settings.keys.keymap_mut();
        map.bind("figure:wave", "KeyB");
        assert_eq!(
            map.resolve("KeyB", &Scene::Play, false).unwrap().id,
            "figure:wave"
        );
    }
}
